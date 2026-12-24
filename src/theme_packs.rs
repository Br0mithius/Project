//! Theme packs: groups of cards measured together in real decks (`data/theme_packs.tsv`,
//! written by the synergy tests, one row per pack, size, commander and table). The Packs page
//! (`gui::packs_view`) shows them; nothing here draws, so a search can read them too.
//!
//! A pack is only suggested at a size every table confirmed (`Pack::pays_at`): what was
//! screened, or measured without a gain, never reads as one.

use crate::analysis;
use crate::card::Card;
use crate::cohesion;
use crate::db::{CardDb, Collection, Rules};
use crate::deck::Deck;
use std::sync::OnceLock;

/// The measured packs. With the feature `sample-packs` (never in a release) made-up ones, to
/// look at the page with; `SAMPLE` says so on it.
#[cfg(not(feature = "sample-packs"))]
const FILE: &str = include_str!("../data/theme_packs.tsv");
#[cfg(feature = "sample-packs")]
const FILE: &str = include_str!("../research/ui/sample_theme_packs.tsv");
pub const SAMPLE: bool = cfg!(feature = "sample-packs");

const COLUMNS: [&str; 19] = [
    "pack", "title", "kind", "why", "commander", "core", "support", "size", "cut", "gain", "gain_se",
    "synergy", "synergy_se", "tables", "games", "seeds", "sim", "status", "source",
];

/// Where every change has to hold up (research/METHODOLOGY.md): a result needs a row at each.
pub const TABLES: [&str; 2] = ["realistic", "stress"];

/// Two standard errors.
fn clear(gain: f32, se: f32) -> bool {
    gain >= 2.0 * se
}

/// Clearly up at one of the tables at least, and clearly down at none.
fn holds(tables: impl Iterator<Item = (f32, f32)>) -> bool {
    let tables: Vec<_> = tables.collect();
    tables.iter().any(|t| clear(t.0, t.1)) && !tables.iter().any(|t| clear(-t.0, t.1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Cards that work with one commander.
    Commander,
    /// Cards that work with each other.
    Theme,
    /// Two groups (core and support) that get in each other's way.
    Clash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Held up on fresh games.
    Confirmed,
    /// Only screened: not a result yet.
    Screened,
    /// Tested, and no gain found.
    Null,
}

/// One measurement: a pack at a size, in one commander's deck, at one table.
#[derive(Debug, Clone)]
pub struct Row {
    /// A commander's name, or "any".
    pub commander: String,
    /// The pack's first `size` cards were in the deck.
    pub size: usize,
    /// What left the deck for them.
    pub cut: Vec<String>,
    /// Win-rate points of the whole change, and its standard error.
    pub gain: f32,
    pub gain_se: f32,
    /// The part of it beyond the cards' own values.
    pub synergy: f32,
    pub synergy_se: f32,
    /// "realistic", "stress" or "peer".
    pub table: String,
    pub games: u64,
    pub seeds: u32,
    pub sim: u32,
    pub status: Status,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct Pack {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub why: String,
    /// Best first.
    pub core: Vec<String>,
    pub support: Vec<String>,
    pub rows: Vec<Row>,
}

/// The shipped packs. A file that can't be read gives none (a test reads it).
pub fn all() -> &'static [Pack] {
    static PACKS: OnceLock<Vec<Pack>> = OnceLock::new();
    PACKS.get_or_init(|| parse(FILE).unwrap_or_default())
}

pub fn parse(text: &str) -> Result<Vec<Pack>, String> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r')).enumerate();
    let head = lines.next().map(|(_, l)| l).unwrap_or_default();
    if head.split('\t').ne(COLUMNS) {
        return Err(format!("line 1: the columns should be {}", COLUMNS.join(", ")));
    }
    let mut packs: Vec<Pack> = Vec::new();
    for (i, line) in lines.filter(|(_, l)| !l.trim().is_empty()) {
        let bad = |what: &str| format!("line {}: {}", i + 1, what);
        let f: Vec<&str> = line.split('\t').map(str::trim).collect();
        if f.len() != COLUMNS.len() {
            return Err(bad(&format!("{} columns, not {}", f.len(), COLUMNS.len())));
        }
        let num = |k: usize| {
            f[k].parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| bad(&format!("{} is not a number", COLUMNS[k])))
        };
        let whole = |k: usize| {
            f[k].parse::<u64>().map_err(|_| bad(&format!("{} is not a whole number", COLUMNS[k])))
        };
        let names = |k: usize| -> Vec<String> {
            f[k].split('|').map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect()
        };
        let row = Row {
            commander: f[4].into(),
            size: whole(7)? as usize,
            cut: names(8),
            gain: num(9)?,
            gain_se: num(10)?,
            synergy: num(11)?,
            synergy_se: num(12)?,
            table: f[13].into(),
            games: whole(14)?,
            seeds: whole(15)? as u32,
            sim: whole(16)? as u32,
            status: match f[17] {
                "confirmed" => Status::Confirmed,
                "screened" => Status::Screened,
                "null" => Status::Null,
                _ => return Err(bad("status should be confirmed, screened or null")),
            },
            source: f[18].into(),
        };
        let pack = Pack {
            id: f[0].into(),
            title: f[1].into(),
            kind: match f[2] {
                "commander" => Kind::Commander,
                "theme" => Kind::Theme,
                "clash" => Kind::Clash,
                _ => return Err(bad("kind should be commander, theme or clash")),
            },
            why: f[3].into(),
            core: names(5),
            support: names(6),
            rows: Vec::new(),
        };
        match packs.iter_mut().find(|p| p.id == pack.id) {
            Some(p) => {
                let same = p.title == pack.title
                    && p.kind == pack.kind
                    && p.why == pack.why
                    && p.core == pack.core
                    && p.support == pack.support;
                if !same {
                    return Err(bad("this row describes the pack differently from an earlier one"));
                }
                p.rows.push(row);
            }
            None => packs.push(Pack { rows: vec![row], ..pack }),
        }
    }
    Ok(packs)
}

impl Pack {
    /// Every card, best first: the core, then its support.
    pub fn cards(&self) -> impl Iterator<Item = &String> {
        self.core.iter().chain(&self.support)
    }

    /// The commander whose measurements speak for `commander`'s deck: its own, else "any",
    /// else the first one measured (another deck: the page says so).
    pub fn measured_with(&self, commander: Option<&str>) -> Option<&str> {
        let has = |n: &str| self.rows.iter().find(|r| r.commander == n).map(|r| r.commander.as_str());
        commander
            .and_then(has)
            .or_else(|| has("any"))
            .or_else(|| self.rows.first().map(|r| r.commander.as_str()))
    }

    /// The measurements in `commander`'s deck at `size`, one a table.
    pub fn results<'a>(&'a self, commander: &'a str, size: usize) -> impl Iterator<Item = &'a Row> {
        self.rows.iter().filter(move |r| r.commander == commander && r.size == size)
    }

    /// Measured at both of `TABLES`, and every row there is confirmed.
    fn confirmed_at(&self, commander: &str, size: usize) -> bool {
        TABLES.iter().all(|t| self.results(commander, size).any(|r| r.table == *t))
            && self.results(commander, size).all(|r| r.status == Status::Confirmed)
    }

    /// Does the pack win more games in `commander`'s deck at `size`? Both tables must have
    /// confirmed it, with a clear gain somewhere and a clear loss nowhere.
    pub fn pays_at(&self, commander: &str, size: usize) -> bool {
        self.kind != Kind::Clash
            && self.confirmed_at(commander, size)
            && holds(self.results(commander, size).map(|r| (r.gain, r.gain_se)))
    }

    /// Do the two sides get in each other's way at `size`? The same rule, for a loss.
    pub fn clashes_at(&self, commander: &str, size: usize) -> bool {
        self.kind == Kind::Clash
            && self.confirmed_at(commander, size)
            && holds(self.results(commander, size).map(|r| (-r.synergy, r.synergy_se)))
    }

    /// Is `more` clearly better than `size`, table by table?
    fn better_at(&self, commander: &str, more: usize, size: usize) -> bool {
        holds(self.results(commander, more).filter_map(|a| {
            let b = self.results(commander, size).find(|b| b.table == a.table)?;
            Some((a.gain - b.gain, a.gain_se.hypot(b.gain_se)))
        }))
    }

    fn held(&self, deck: &Deck) -> usize {
        self.cards().filter(|n| deck.used(n) > 0).count()
    }

    /// The largest paying size `deck` has reached, and whether with the very cards tested.
    pub fn playing(&self, commander: &str, deck: &Deck) -> Option<(usize, bool)> {
        let held = self.held(deck);
        let size = self.paying_sizes(commander).into_iter().rfind(|&n| n <= held)?;
        Some((size, self.cards().take(size).all(|n| deck.used(n) > 0)))
    }

    /// The largest measured clash `deck` holds enough cards for, some from each side.
    pub fn clash_in(&self, commander: &str, deck: &Deck) -> Option<usize> {
        let side = |s: &[String]| s.iter().any(|n| deck.used(n) > 0);
        if !side(&self.core) || !side(&self.support) {
            return None;
        }
        let held = self.held(deck);
        self.rows
            .iter()
            .map(|r| r.size)
            .filter(|&n| n <= held && self.clashes_at(commander, n))
            .max()
    }

    /// The sizes that pay in `commander`'s deck, smallest first.
    pub fn paying_sizes(&self, commander: &str) -> Vec<usize> {
        let mut sizes: Vec<usize> = self.rows.iter().map(|r| r.size).collect();
        sizes.sort_unstable();
        sizes.dedup();
        sizes.retain(|&n| self.pays_at(commander, n));
        sizes
    }

    /// The sizes fully tested in `commander`'s deck that don't pay, smallest first. A size that
    /// was only screened isn't one: it says nothing about the others.
    pub fn flat_sizes(&self, commander: &str) -> Vec<usize> {
        let mut sizes: Vec<usize> = self.rows.iter().map(|r| r.size).collect();
        sizes.sort_unstable();
        sizes.dedup();
        sizes.retain(|&n| {
            TABLES.iter().all(|t| self.results(commander, n).any(|r| r.table == *t))
                && self.results(commander, n).all(|r| r.status != Status::Screened)
                && !self.pays_at(commander, n)
        });
        sizes
    }

    /// At least half of the pack's cards fit the deck's colours.
    pub fn fits(&self, deck: &Deck, db: &CardDb) -> bool {
        let Some(id) = deck.identity(db) else {
            return true;
        };
        let ok = self
            .cards()
            .filter(|n| db.get(n).is_some_and(|c| c.identity().is_subset_of(id)))
            .count();
        2 * ok >= self.core.len() + self.support.len()
    }
}

/// Where one pack card stands for a deck and a pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Have {
    InDeck,
    /// Owned and free to go in.
    Owned,
    Missing,
    /// Outside the commander's colours, or on the never-use list.
    CannotPlay,
}

pub fn have(name: &str, deck: &Deck, db: &CardDb, coll: &Collection, rules: &Rules) -> Have {
    let Some(card) = db.get(name) else {
        return Have::CannotPlay;
    };
    if deck.used(name) > 0 {
        return Have::InDeck;
    }
    let colours = !rules.enforce_color_identity
        || deck.identity(db).is_none_or(|id| card.identity().is_subset_of(id));
    if !colours || rules.avoids(name) {
        Have::CannotPlay
    } else if analysis::available(card, deck, coll, rules) > 0 {
        Have::Owned
    } else {
        Have::Missing
    }
}

/// The change that brings a deck up to a size of the pack.
#[derive(Debug, Clone)]
pub struct Change {
    /// The commander whose measurements this rests on.
    pub measured_with: String,
    pub size: usize,
    /// (card out, card in).
    pub swaps: Vec<(String, String)>,
    /// Pack cards the deck already holds.
    pub had: usize,
    /// The tested deck held exactly these pack cards; false when the player lacks some of
    /// them and later ones in the pack take their place.
    pub as_tested: bool,
    pub deck: Deck,
}

/// What to change to play `pack` at its smallest paying size, or, from a size that pays, at
/// a larger one that is clearly better. None when there is no such size, the player lacks the
/// cards, or the deck has nothing it can spare.
pub fn change(
    pack: &Pack,
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
) -> Option<Change> {
    let with = pack.measured_with(deck.commander.as_deref())?.to_string();
    let had = pack.held(deck);
    let now = pack.playing(&with, deck).map(|p| p.0);
    let size = pack
        .paying_sizes(&with)
        .into_iter()
        .find(|&n| n > had && now.is_none_or(|at| pack.better_at(&with, n, at)))?;
    let add: Vec<&String> = pack
        .cards()
        .filter(|n| have(n, deck, db, coll, rules) == Have::Owned)
        .take(size - had)
        .collect();
    if had + add.len() < size {
        return None;
    }
    let guard = deck.commander.as_deref().and_then(|c| db.get(c)).is_some_and(analysis::cohesive_plan);
    let mut cuts: Vec<String> = analysis::weakest(deck, db, rules)
        .into_iter()
        .map(|w| w.card.name.clone())
        .filter(|n| !rules.keeps(n) && !rules.lab_keep.contains(n) && !pack.cards().any(|p| p == n))
        .collect();
    let mut out = deck.clone();
    let mut swaps = Vec::new();
    for a in add {
        let k = cuts
            .iter()
            .position(|c| !guard || cohesion::swap_keeps_plan(&out, db, c, a, 1))?;
        let cut = cuts.remove(k);
        out.remove(&cut, 1);
        out.add(a, 1);
        swaps.push((cut, a.clone()));
    }
    let as_tested = pack.cards().take(size).all(|n| out.used(n) > 0);
    Some(Change { measured_with: with, size, swaps, had, as_tested, deck: out })
}

/// What a file may not say (`parse` checks the form): run on the shipped file by a test.
pub fn problems(packs: &[Pack], db: &CardDb) -> Vec<String> {
    let mut out = Vec::new();
    for p in packs {
        let mut say = |t: String| out.push(format!("{}: {}", p.id, t));
        if p.id.is_empty() || p.title.is_empty() || p.why.is_empty() {
            say("needs an id, a title and a why".into());
        }
        if p.core.is_empty() || p.kind == Kind::Clash && p.support.is_empty() {
            say("has no cards (a clash needs both sides)".into());
        }
        let mut seen = std::collections::HashSet::new();
        for n in p.cards() {
            if !seen.insert(n) {
                say(format!("lists {} twice", n));
            }
            match db.get(n) {
                None => say(format!("{} is not a card", n)),
                Some(c) if c.name != *n => say(format!("{} is written {}", n, c.name)),
                Some(c) if c.is_land() => say(format!("{} is a land", n)),
                _ => {}
            }
        }
        for r in &p.rows {
            let at = format!("{} at size {}, {}", r.commander, r.size, r.table);
            if r.commander != "any" && !db.get(&r.commander).is_some_and(Card::can_be_commander) {
                say(format!("{} is not a commander", r.commander));
            }
            if r.size == 0 || r.size > seen.len() {
                say(format!("{}: the pack has {} cards", at, seen.len()));
            }
            if !["realistic", "stress", "peer"].contains(&r.table.as_str()) {
                say(format!("{}: unknown table", at));
            }
            if r.gain_se <= 0.0 || r.synergy_se <= 0.0 {
                say(format!("{}: a measurement needs an error", at));
            }
            if p.rows.iter().filter(|o| {
                (&o.commander, o.size, &o.table) == (&r.commander, r.size, &r.table)
            }).count() > 1 {
                say(format!("{}: measured twice", at));
            }
            if r.status != Status::Confirmed {
                continue;
            }
            if r.seeds < 8 {
                say(format!("{}: confirmed on {} seeds, not 8", at, r.seeds));
            }
            for t in TABLES {
                if !p.results(&r.commander, r.size).any(|o| o.table == t) {
                    say(format!("{}: confirmed without a {} row", at, t));
                }
            }
            let clear = p.results(&r.commander, r.size).any(|o| match p.kind {
                Kind::Clash => clear(-o.synergy, o.synergy_se),
                _ => clear(o.gain, o.gain_se),
            });
            if !clear {
                say(format!("{}: confirmed without a clear result at any table", at));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const THANOS: &str = "Thanos, the Mad Titan";

    fn setup() -> (CardDb, Collection, Rules, Deck) {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let db = CardDb::load(&root.join("data/cards.json")).unwrap();
        let coll = Collection::load(&root.join("data/collection.txt")).unwrap();
        let rules = Rules { deck_size: 75, singleton: true, ..Default::default() };
        let list = root.join("league_data/decks/Brom - Thanos 75-card singleton (Dec 24).txt");
        let deck = Deck::from_text("t", &std::fs::read_to_string(list).unwrap(), &db);
        (db, coll, rules, deck)
    }

    /// One row; the pack holds `cards`.
    fn row(kind: &str, cards: &str, size: u32, gain: f32, table: &str, status: &str) -> String {
        [
            "p", "A pack", kind, "Because.", THANOS, cards, "", &size.to_string(), "",
            &gain.to_string(), "0.4", "0.2", "0.3", table, "20000", "8", "89", status,
            "research/METHODOLOGY.md",
        ]
        .join("\t")
    }

    /// The same result at both tables.
    fn both(kind: &str, cards: &str, size: u32, gain: f32) -> Vec<String> {
        TABLES.iter().map(|t| row(kind, cards, size, gain, t, "confirmed")).collect()
    }

    fn file(rows: &[String]) -> Vec<Pack> {
        parse(&format!("{}\n{}", COLUMNS.join("\t"), rows.join("\n"))).unwrap()
    }

    /// The file that ships: readable, true to the cards, its notes in the repo, and measured.
    #[test]
    fn the_shipped_file_is_sound() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(root.join("data/theme_packs.tsv")).unwrap();
        let packs = parse(&text).unwrap();
        assert_eq!(problems(&packs, &setup().0), Vec::<String>::new());
        for r in packs.iter().flat_map(|p| &p.rows) {
            assert!(!r.source.is_empty() && root.join(&r.source).is_file(), "no notes at {:?}", r.source);
            assert!(!r.source.contains("sample"), "made-up rows can't ship");
        }
        assert!(!text.to_lowercase().contains("made-up"), "made-up rows can't ship");
        #[cfg(not(feature = "sample-packs"))]
        assert_eq!(FILE, text);
    }

    #[test]
    fn a_pack_pays_only_when_every_table_confirms_it() {
        let cards = "Vampire Nighthawk|Cloudblazer|Storm, Windrider|Doctor Doom";
        let pays = |rows: &[String]| file(rows)[0].paying_sizes(THANOS);
        let good = row("theme", cards, 3, 2.0, "realistic", "confirmed");
        // One table alone is no result, whichever it is.
        assert!(pays(&[good.clone()]).is_empty());
        assert!(pays(&[row("theme", cards, 3, 2.0, "peer", "confirmed")]).is_empty());
        assert_eq!(pays(&both("theme", cards, 3, 2.0)), vec![3]);
        // Even at the second table is fine; a clear loss, a screen or a null there isn't.
        assert_eq!(pays(&[good.clone(), row("theme", cards, 3, -0.3, "stress", "confirmed")]), vec![3]);
        assert!(pays(&[good.clone(), row("theme", cards, 3, -1.5, "stress", "confirmed")]).is_empty());
        assert!(pays(&[good.clone(), row("theme", cards, 3, 2.0, "stress", "screened")]).is_empty());
        assert!(pays(&[good.clone(), row("theme", cards, 3, 0.1, "stress", "null")]).is_empty());
        assert!(pays(&[row("theme", cards, 3, 9.0, "realistic", "screened")]).is_empty());
        // A clash is never a pack to play.
        assert!(pays(&both("clash", cards, 3, 9.0)).is_empty());
        // Sizes are judged apart, and other commanders' rows don't count as this one's.
        let mut rows = both("theme", cards, 3, 2.0);
        rows.push(row("theme", cards, 2, 0.1, "realistic", "null"));
        let p = file(&rows);
        assert_eq!(p[0].paying_sizes(THANOS), vec![3]);
        assert!(p[0].flat_sizes(THANOS).is_empty(), "size 2 has one table");
        assert!(p[0].paying_sizes("Kwia Vigorbloom").is_empty());
        assert_eq!(p[0].measured_with(Some("Kwia Vigorbloom")), Some(THANOS));
    }

    /// Artifacts, 24 Dec: 8 cards tested on eight seeds, 16 only screened.
    #[test]
    fn a_screened_size_does_not_hide_a_tested_one() {
        let cards = "Cloudblazer|Doctor Doom|Fumigate";
        let mut rows = Vec::new();
        for t in TABLES {
            rows.push(row("theme", cards, 2, -0.4, t, "null"));
            rows.push(row("theme", cards, 3, -6.0, t, "screened"));
        }
        assert_eq!(file(&rows)[0].flat_sizes(THANOS), vec![2]);
        assert!(file(&rows)[0].flat_sizes("Kwia Vigorbloom").is_empty());
        assert!(file(&rows)[0].paying_sizes(THANOS).is_empty());
    }

    #[test]
    fn a_change_keeps_the_deck_legal() {
        let (db, coll, rules, deck) = setup();
        // Two in the deck already, then owned cards that aren't, then one nobody has.
        let free: Vec<String> = db
            .cards
            .iter()
            .filter(|c| c.is_creature() && have(&c.name, &deck, &db, &coll, &rules) == Have::Owned)
            .map(|c| c.name.clone())
            .take(3)
            .collect();
        assert_eq!(free.len(), 3);
        let cards = format!("Cloudblazer|Doctor Doom|{}", free.join("|"));
        let p = &file(&both("theme", &cards, 4, 2.0))[0];
        let c = change(p, &deck, &db, &coll, &rules).unwrap();
        assert_eq!((c.size, c.had, c.swaps.len(), c.as_tested), (4, 2, 2, true));
        assert_eq!(c.deck.main_count(), deck.main_count());
        for (cut, add) in &c.swaps {
            assert!(deck.used(cut) > 0 && c.deck.used(cut) == 0);
            assert!(deck.used(add) == 0 && c.deck.used(add) == 1);
            assert!(!p.cards().any(|n| n == cut) && !db.get(cut).unwrap().is_land());
        }
        // There already: nothing to change.
        assert!(change(p, &c.deck, &db, &coll, &rules).is_none());
        // Kept cards stay in.
        let mut keep = rules.clone();
        keep.keep = c.swaps.iter().map(|s| s.0.clone()).collect();
        let k = change(p, &deck, &db, &coll, &keep).unwrap();
        assert!(k.swaps.iter().all(|s| !keep.keep.contains(&s.0)));
        // Not enough owned cards for the size that pays: no half pack.
        let none = Collection::new(std::path::PathBuf::new(), Default::default());
        assert!(change(p, &deck, &db, &none, &rules).is_none());
        // A missing card in the tested part: a later one fills in, and it says so.
        let missing = db
            .cards
            .iter()
            .find(|c| c.is_creature() && have(&c.name, &deck, &db, &coll, &rules) == Have::Missing)
            .unwrap();
        let cards = format!("{}|{}", missing.name, cards);
        let p = &file(&both("theme", &cards, 4, 2.0))[0];
        assert!(!change(p, &deck, &db, &coll, &rules).unwrap().as_tested);
    }

    #[test]
    fn a_deck_is_not_talked_into_a_worse_size() {
        let (db, coll, rules, deck) = setup();
        let free: Vec<String> = db
            .cards
            .iter()
            .filter(|c| c.is_creature() && have(&c.name, &deck, &db, &coll, &rules) == Have::Owned)
            .map(|c| c.name.clone())
            .take(2)
            .collect();
        let cards = format!("Cloudblazer|Doctor Doom|{}", free.join("|"));
        let to = |small: f32, large: f32| {
            let mut rows = both("theme", &cards, 2, small);
            rows.extend(both("theme", &cards, 4, large));
            let p = &file(&rows)[0];
            assert_eq!(p.playing(THANOS, &deck), Some((2, true)));
            change(p, &deck, &db, &coll, &rules).map(|c| c.size)
        };
        assert_eq!(to(3.0, 1.0), None);
        // Within the margin of error isn't better.
        assert_eq!(to(2.0, 2.5), None);
        assert_eq!(to(1.0, 4.0), Some(4));
        // As many cards as a paying size, but not the tested ones: said, not hidden.
        let p = &file(&both("theme", &format!("{}|Cloudblazer|Doctor Doom", free[0]), 2, 2.0))[0];
        assert_eq!(p.playing(THANOS, &deck), Some((2, false)));
    }

    #[test]
    fn a_clash_needs_both_tables_and_its_size() {
        let deck = setup().3;
        let row = |table: &str, size: &str, synergy: &str, status: &str| {
            [
                "c", "A clash", "clash", "Because.", THANOS, "Fumigate", "Doctor Doom|Cloudblazer|Sphinx's Tutelage",
                size, "", "0", "0.4", synergy, "0.3", table, "20000", "8", "89", status, "research/METHODOLOGY.md",
            ]
            .join("\t")
        };
        let at = |rows: &[String]| file(rows)[0].clash_in(THANOS, &deck);
        let real = row("realistic", "3", "-1.5", "confirmed");
        assert_eq!(at(&[real.clone()]), None);
        assert_eq!(at(&[real.clone(), row("stress", "3", "-0.2", "confirmed")]), Some(3));
        assert_eq!(at(&[real.clone(), row("stress", "3", "-0.2", "null")]), None);
        assert_eq!(at(&[real.clone(), row("stress", "3", "1.5", "confirmed")]), None);
        // The deck holds three of the four cards: a clash measured with four isn't its own.
        let four = [row("realistic", "4", "-1.5", "confirmed"), row("stress", "4", "-1.5", "confirmed")];
        assert_eq!(at(&four), None);
        let mut without = deck.clone();
        without.remove("Fumigate", 1);
        let p = file(&[real, row("stress", "3", "-1.5", "confirmed")]);
        assert_eq!(p[0].clash_in(THANOS, &without), None);
    }

    #[test]
    fn bad_files_are_refused() {
        let db = setup().0;
        assert!(parse("pack\ttitle\n").is_err());
        let cards = "Cloudblazer|Doctor Doom";
        let ok = row("theme", cards, 2, 2.0, "realistic", "confirmed");
        let other = row("theme", cards, 2, 0.2, "stress", "confirmed");
        assert!(problems(&file(&[ok.clone(), other.clone()]), &db).is_empty());
        assert!(!problems(&file(&[ok.clone()]), &db).is_empty(), "one table");
        let head = COLUMNS.join("\t");
        for bad in [
            ok.replace("confirmed", "sure"),
            ok.replace("20000", "many"),
            ok.replace("\t0.4\t", "\tNaN\t"),
            format!("{}\n{}", ok, ok.replace("Because.", "Another reason.")),
        ] {
            assert!(parse(&format!("{head}\n{bad}")).is_err(), "{bad}");
        }
        for bad in [
            ok.replace("Cloudblazer", "Cloud Blazer"),
            ok.replace("Cloudblazer", "Command Tower"),
            ok.replace("Cloudblazer", "Doctor Doom"),
            ok.replace(THANOS, "Sol Ring"),
            ok.replace("realistic", "home"),
            ok.replace("\t8\t89", "\t4\t89"),
            ok.replace("\t0.4\t", "\t0\t"),
            both("theme", cards, 3, 2.0).join("\n"),
            both("theme", cards, 2, 0.5).join("\n"),
            both("clash", cards, 2, 2.0).join("\n"),
            format!("{ok}\n{ok}"),
        ] {
            // The second table's row, told the same way, so only the fault itself is refused.
            let first = bad.lines().next().unwrap();
            let rows = if bad.contains("\tstress\t") {
                vec![bad.clone()]
            } else {
                vec![bad.clone(), first.replace("realistic", "stress").replace("\thome\t", "\tstress\t")]
            };
            assert!(!problems(&file(&rows), &db).is_empty(), "{bad}");
        }
    }
}
