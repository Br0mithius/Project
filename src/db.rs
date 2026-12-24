//! Card database, owned collection and format rules, all stored as plain files under `data/`.

use crate::card::{BASIC_FOR_COLOR, COLORS, Card};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use crate::vfs as fs;
use std::path::{Path, PathBuf};

/// Lower-cases and strips punctuation so "Ka-Zar" matches "kazar" and curly quotes match straight ones.
/// Two-faced names ("Bilbo Baggins, Burglar // Take a Glance", as Mana Mixer and ManaBox
/// export Adventures and double-faced cards) match their front face.
pub fn normalize(name: &str) -> String {
    let name = name.split(" // ").next().unwrap_or(name);
    name.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone)]
pub struct CardDb {
    pub cards: Vec<Card>,
    /// Playgroup.gg commander win rates by normalised name.
    pub commander_stats: HashMap<String, crate::ratings::CommanderStat>,
    /// EDHREC card ranks and commander pages (empty until downloaded).
    pub edhrec: crate::edhrec::Edhrec,
    /// When the Scryfall Tagger tags were downloaded ("" = never).
    pub tags_date: String,
    /// Card power measured by playtests across decks (empty until measured).
    pub sim_values: crate::playtest::simvalues::SimValues,
    /// New sets that are on (`sets`): their cards are in `cards` but not in cards.json.
    pub extra_sets: Vec<String>,
    /// Normalised names of the cards those sets added.
    extra_cards: std::collections::HashSet<String>,
    /// Normalised name -> position in `cards`, so lookups don't scan the whole set.
    index: HashMap<String, usize>,
    /// Normalised name of each card, same order as `cards` (for searching).
    pub norm: Vec<String>,
}

pub enum Lookup<'a> {
    Found(&'a Card),
    Ambiguous(Vec<&'a Card>),
    NotFound(Vec<&'a Card>),
}

impl CardDb {
    /// The cards in `path` (cards.json) and those of the new sets that are on in its folder.
    pub fn load(path: &Path) -> Result<CardDb, String> {
        let on = path.parent().map(crate::sets::readable).unwrap_or_default();
        Self::load_sets(path, &on)
    }

    /// The same with exactly these new sets on (`["TRK"]`), whatever the folder says.
    pub fn load_with_sets(path: &Path, codes: &[&str]) -> Result<CardDb, String> {
        Self::load_sets(path, &codes.iter().map(|c| c.to_string()).collect::<Vec<_>>())
    }

    fn load_sets(path: &Path, on: &[String]) -> Result<CardDb, String> {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("could not read {}: {}", path.display(), e))?;
        let mut cards: Vec<Card> = serde_json::from_str(&text)
            .map_err(|e| format!("could not parse {}: {}", path.display(), e))?;
        let added = match path.parent() {
            Some(dir) => crate::sets::add(dir, on, &mut cards)?,
            None => Default::default(),
        };
        for (i, name) in BASIC_FOR_COLOR.iter().enumerate() {
            if !cards.iter().any(|c| c.name == *name) {
                cards.push(Card::basic_land(name, COLORS[i]));
            }
        }
        let mut db = CardDb::new(cards);
        db.extra_sets = added.codes;
        db.extra_cards = added.names;
        Ok(db)
    }

    pub fn new(mut cards: Vec<Card>) -> CardDb {
        cards.sort_by(|a, b| a.name.cmp(&b.name));
        let mut db = CardDb {
            cards,
            commander_stats: HashMap::new(),
            edhrec: Default::default(),
            tags_date: String::new(),
            sim_values: Default::default(),
            extra_sets: Vec::new(),
            extra_cards: Default::default(),
            index: HashMap::new(),
            norm: Vec::new(),
        };
        db.reindex();
        db
    }

    /// Loads Playgroup.gg commander stats, EDHREC data and Scryfall tags saved in `data_dir`.
    pub fn attach_ratings(&mut self, data_dir: &Path) {
        crate::ratings::remove_17lands_data(data_dir);
        self.commander_stats = crate::ratings::load_commander_stats(data_dir)
            .commanders
            .into_iter()
            .map(|(k, v)| (normalize(&k), v))
            .collect();
        let edhrec = crate::edhrec::Edhrec::new(crate::edhrec::load_file(data_dir), self);
        self.edhrec = edhrec;
        self.sim_values = crate::playtest::simvalues::SimValues::load(data_dir);
        let tags = crate::tags::load_file(data_dir);
        self.tags_date = tags.fetched.clone();
        let tags: HashMap<String, Vec<String>> = tags
            .cards
            .into_iter()
            .map(|(k, v)| (normalize(&k), v))
            .collect();
        for (card, key) in self.cards.iter_mut().zip(&self.norm) {
            let new = tags.get(key).cloned().unwrap_or_default();
            if card.tags != new {
                card.tags = new;
                // Roles include tag roles, so work them out again.
                card.roles_cache = Default::default();
            }
        }
    }

    /// Set codes of the league's booster sets in the database (not staples or promos).
    pub fn league_sets(&self) -> Vec<String> {
        let mut sets: Vec<String> = Vec::new();
        for c in &self.cards {
            if !c.set.is_empty() && c.set != "LEAGUE" && c.set != "CMR" && !sets.contains(&c.set) {
                sets.push(c.set.clone());
            }
        }
        // The league's starter set first.
        sets.sort_by_key(|s| if s == "MSH" { 0 } else { 1 });
        sets
    }

    pub fn commander_stat(&self, name: &str) -> Option<&crate::ratings::CommanderStat> {
        self.commander_stats.get(&normalize(name))
    }

    /// Call after changing `cards` (e.g. adding a card by hand).
    pub fn reindex(&mut self) {
        self.cards.sort_by(|a, b| a.name.cmp(&b.name));
        self.norm = self.cards.iter().map(|c| normalize(&c.name)).collect();
        self.index = self
            .norm
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i))
            .collect();
    }

    /// Is this card here only because a new set is on (`sets`)?
    pub fn is_extra(&self, c: &Card) -> bool {
        self.extra_sets.contains(&c.set) && self.extra_cards.contains(&normalize(&c.name))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let custom: Vec<&Card> = self
            .cards
            .iter()
            .filter(|c| !c.is_basic() && !self.is_extra(c))
            .collect();
        let json = serde_json::to_string_pretty(&custom).map_err(|e| e.to_string())?;
        fs::write(path, json + "\n")
            .map_err(|e| format!("could not write {}: {}", path.display(), e))
    }

    pub fn get(&self, name: &str) -> Option<&Card> {
        // Exact names (the common case) skip normalising.
        if let Ok(i) = self.cards.binary_search_by(|c| c.name.as_str().cmp(name)) {
            return Some(&self.cards[i]);
        }
        self.index.get(&normalize(name)).map(|&i| &self.cards[i])
    }

    /// Resolves what the user typed: exact, then unique prefix, then unique substring,
    /// then every word present. Falls back to close spellings for "did you mean".
    pub fn lookup(&self, query: &str) -> Lookup<'_> {
        let q = normalize(query);
        if q.is_empty() {
            return Lookup::NotFound(vec![]);
        }
        if let Some(c) = self.get(query) {
            return Lookup::Found(c);
        }
        let tiers: [Box<dyn Fn(&str) -> bool>; 3] = [
            Box::new(|n: &str| n.starts_with(&q)),
            Box::new(|n: &str| n.contains(&q)),
            Box::new(|n: &str| q.split(' ').all(|w| n.contains(w))),
        ];
        for tier in tiers.iter() {
            let hits: Vec<&Card> = self
                .cards
                .iter()
                .filter(|c| tier(&normalize(&c.name)))
                .collect();
            match hits.len() {
                0 => continue,
                1 => return Lookup::Found(hits[0]),
                _ => return Lookup::Ambiguous(hits),
            }
        }
        let mut close: Vec<(usize, &Card)> = self
            .cards
            .iter()
            .map(|c| (edit_distance(&q, &normalize(&c.name)), c))
            .filter(|(d, _)| *d <= 4.max(q.len() / 3))
            .collect();
        close.sort_by_key(|(d, _)| *d);
        Lookup::NotFound(close.into_iter().take(5).map(|(_, c)| c).collect())
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Parses "2 Roxxon Brutes", "2x Roxxon Brutes" or "Roxxon Brutes" into (count, name).
pub fn parse_count_line(line: &str) -> Option<(u32, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
        return None;
    }
    let (first, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let num = first.trim_end_matches(['x', 'X']);
    match num.parse::<u32>() {
        Ok(n) if !rest.trim().is_empty() => Some((n, rest.trim().to_string())),
        _ => Some((1, line.to_string())),
    }
}

/// The cards you physically own, kept in `data/collection.txt` as "count name" lines.
#[derive(Clone)]
pub struct Collection {
    pub path: PathBuf,
    /// Read freely, but never edit in place: ownership lookups (`owned`) go through
    /// `index`, which would then disagree. Use `adjust`, `filtered` or `Collection::new`.
    pub counts: BTreeMap<String, u32>,
    /// Normalised name -> copies owned, for fast lookups.
    index: HashMap<String, u32>,
}

impl Collection {
    pub fn load(path: &Path) -> Result<Collection, String> {
        let mut counts = BTreeMap::new();
        if crate::vfs::exists(&path) {
            let text = fs::read_to_string(path)
                .map_err(|e| format!("could not read {}: {}", path.display(), e))?;
            for line in text.lines() {
                if let Some((n, name)) = parse_count_line(line) {
                    *counts.entry(name).or_insert(0) += n;
                }
            }
        }
        Ok(Collection::new(path.to_path_buf(), counts))
    }

    pub fn new(path: PathBuf, counts: BTreeMap<String, u32>) -> Collection {
        let mut c = Collection {
            path,
            counts,
            index: HashMap::new(),
        };
        c.reindex();
        c
    }

    fn reindex(&mut self) {
        self.index.clear();
        for (k, v) in &self.counts {
            *self.index.entry(normalize(k)).or_insert(0) += v;
        }
    }

    pub fn owned(&self, name: &str) -> u32 {
        if let Some(v) = self.counts.get(name) {
            if self.index.get(&normalize(name)) == Some(v) {
                return *v;
            }
        }
        *self.index.get(&normalize(name)).unwrap_or(&0)
    }

    pub fn total(&self) -> u32 {
        self.counts.values().sum()
    }

    /// Replaces the whole pool (e.g. from a Mana Mixer import), saving the old file as
    /// collection.backup.txt first.
    pub fn replace_all(
        &mut self,
        counts: BTreeMap<String, u32>,
        header: &str,
    ) -> Result<(), String> {
        if crate::vfs::exists(&self.path) {
            let _ = fs::copy(
                &self.path,
                self.path.with_file_name("collection.backup.txt"),
            );
        }
        let mut text = String::from(header);
        for (name, n) in &counts {
            text.push_str(&format!("{} {}\n", n, name));
        }
        fs::write(&self.path, text)
            .map_err(|e| format!("could not write {}: {}", self.path.display(), e))?;
        self.counts = counts;
        self.reindex();
        Ok(())
    }

    /// A copy holding only the cards `keep` accepts (index rebuilt, so `owned` agrees).
    pub fn filtered(&self, keep: impl Fn(&str) -> bool) -> Collection {
        let counts = self
            .counts
            .iter()
            .filter(|(k, _)| keep(k))
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        Collection::new(self.path.clone(), counts)
    }

    /// Adjusts a count (negative removes) and rewrites the file, keeping comment lines.
    pub fn adjust(&mut self, name: &str, delta: i64) -> Result<u32, String> {
        let key = self
            .counts
            .keys()
            .find(|k| normalize(k) == normalize(name))
            .cloned()
            .unwrap_or_else(|| name.to_string());
        let cur = *self.counts.get(&key).unwrap_or(&0) as i64;
        let new = (cur + delta).max(0) as u32;
        if new == 0 {
            self.counts.remove(&key);
        } else {
            self.counts.insert(key.clone(), new);
        }
        self.reindex();
        self.rewrite(&key, new)?;
        Ok(new)
    }

    fn rewrite(&self, key: &str, new: u32) -> Result<(), String> {
        let text = fs::read_to_string(&self.path).unwrap_or_default();
        let mut out = Vec::new();
        let mut written = false;
        for line in text.lines() {
            match parse_count_line(line) {
                Some((_, name)) if normalize(&name) == normalize(key) => {
                    if !written && new > 0 {
                        out.push(format!("{} {}", new, key));
                    }
                    written = true;
                }
                _ => out.push(line.to_string()),
            }
        }
        if !written && new > 0 {
            out.push(format!("{} {}", new, key));
        }
        fs::write(&self.path, out.join("\n") + "\n")
            .map_err(|e| format!("could not write {}: {}", self.path.display(), e))
    }
}

/// The never-use list's file name in the data folder.
pub const AVOID_FILE: &str = "avoid.txt";
/// The always-keep list: cards auto-build always includes and nothing ever cuts.
pub const KEEP_FILE: &str = "keep.txt";

/// `Rules::focus_us` by default: the table treats our seat as its archenemy.
/// 1.3 since SIM_VERSION 25 (12 Dec; was 1.5 from SIM 21): the refitted win predictor
/// (`ai::exp::WIN_REFIT`) scores about 5x flatter, so the same factor focused far harder.
/// Hero Thanos S5 vs the league under the refit (10k, seeds 25025/25026): 1.3 = 38.11 +- 0.49,
/// 1.4 = 35.25, 1.5 = 33.01; real 37.5%. League round robin: Will 46.39 -> 41.32 (real 38),
/// Drake 51.73 -> 50.89 (real 38). A rules.json saved with an explicit focus_us keeps it.
pub const FOCUS_US: f32 = 1.3;

fn focus_default() -> f32 {
    FOCUS_US
}

/// How every player gets an opening hand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpeningRule {
    /// The league's house rule (Brom, 24 Dec 2026: "draw 10, can put any number of cards to
    /// the bottom of your library and then redraw to 7"), with the details in `Rules::dig`.
    #[default]
    League,
    /// London mulligans (CR 103.5) with the first one free (CR 103.5c, multiplayer).
    London,
}

/// The numbers of the league's opening draw. It happens once, and the redrawn cards are final
/// (Brom, 24 Dec 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dig {
    /// Cards everyone draws first.
    pub draw: u8,
    /// Cards in hand at the end: at most that many are kept, and the rest is drawn anew.
    /// (As many as `draw`: nothing to choose, the first cards are the hand.)
    pub hand: u8,
}

pub const LEAGUE_DIG: Dig = Dig { draw: 10, hand: 7 };

fn league_dig() -> Dig {
    LEAGUE_DIG
}

/// House rules for the format; editable in-app with `rules <key> <value>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rules {
    /// Players per game; 3+ turns on the multiplayer adjustments in card scoring.
    #[serde(default = "four")]
    pub players: u32,
    pub deck_size: u32,
    /// Whether the commander is one of the `deck_size` cards.
    pub commander_counts_toward_size: bool,
    /// 0 = no limit beyond what you own.
    pub max_copies: u32,
    /// Basic lands are free and unlimited (like a draft/sealed land station).
    pub unlimited_basics: bool,
    pub enforce_color_identity: bool,
    /// Only allow cards from the collection file.
    pub enforce_collection: bool,
    pub starting_life: u32,
    /// One copy of each card (basic lands excepted). Turned on by the league from Session 6.
    #[serde(default)]
    pub singleton: bool,
    /// League session the rules were set for (0 = custom).
    #[serde(default)]
    pub session: u32,
    /// The Prismatic Piper is available without owning it (league partner rule).
    #[serde(default = "yes")]
    pub piper_free: bool,
    /// How opening hands are drawn.
    #[serde(default)]
    pub opening: OpeningRule,
    /// `OpeningRule::League`'s details. Not saved: they are the league's, not a setting.
    #[serde(skip, default = "league_dig")]
    pub dig: Dig,
    /// Which starter-set packs each player in the league opens (for pack odds and the
    /// simulated opponents in playtests).
    #[serde(default)]
    pub roster: crate::packs::Roster,
    /// The data folder these rules belong to (not saved): where the simulated opponents
    /// read pinned opponent info and the Public Pool, and cache their season. `None` =
    /// pure simulation.
    #[serde(skip)]
    pub data_dir: Option<PathBuf>,
    /// How much more the opponents weigh our seat (1 = like any other player): `ai::weight`,
    /// so every opponent-directed choice - whom to attack, target and counter, and how much a
    /// symmetric effect, an attack tax or a block that stops us is worth to them. Default 1.5 (SIM 21, "archenemy"): the league
    /// table singles out the known strongest player (session 10: Drake held counters for
    /// Brom, Will and Drake aimed their removal at him); 1.5 brings Thanos's simulated win
    /// rate near his real record. `lab focus` raises it to 2.5. Applied by the lab's games
    /// (`lab::play_all`: card values, the builder, `policy_ab`), `playtest::win_rate` and
    /// `examples/baseline --hero`. Not saved: a rules file loads with the default.
    #[serde(skip, default = "focus_default")]
    pub focus_us: f32,
    /// Lab games only (`lab::play_all`, so `pod_compare --focus-opp N`): the table's
    /// archenemy is the seat of opponent deck N (0 = the first opponent listed) instead of
    /// ours, weighed `focus_us` times by every other player. For checking a list when another
    /// player draws the table's attention (14 Dec, Brom: targeting shifts between sessions,
    /// Will likely next). Two copies of deck N's file at the table: only the first is the
    /// archenemy. A game where deck N doesn't sit (gauntlet larger than the table) has no
    /// archenemy. `None`: the archenemy is our seat, as before. Not saved.
    #[serde(skip)]
    pub focus_opp: Option<usize>,
    /// Playtest lab only: a land goal for this run in place of the league's (`lab lands 25`).
    #[serde(skip)]
    pub land_goal_override: Option<u32>,
    /// Playtest lab only: cards the lab never cuts (`lab ... keep <card>|<card>`).
    #[serde(skip)]
    pub lab_keep: Vec<String>,
    /// Cards the player never wants in a deck (`data/avoid.txt`): no builder, suggestion or
    /// playtest change uses them, whatever the simulator thinks.
    #[serde(skip)]
    pub avoid: Vec<String>,
    /// Cards the player always wants in (`keep.txt`): auto-build includes them when owned,
    /// and no optimiser, lab or upgrade pass cuts them. (Not in rules.json: without this,
    /// every saved rules.json failed to parse and the app silently used default rules.)
    #[serde(skip)]
    pub keep: Vec<String>,
}

fn yes() -> bool {
    true
}

fn four() -> u32 {
    4
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            players: 4,
            // The league's current format (75-card singleton from Session 6, 11 Dec 2026):
            // what a new data folder or an unreadable rules.json plays. 60 cards and
            // duplicates stay available as custom rules (`rules deck_size 60`).
            deck_size: 75,
            commander_counts_toward_size: true,
            max_copies: 0,
            unlimited_basics: true,
            enforce_color_identity: true,
            enforce_collection: true,
            starting_life: 40,
            singleton: true,
            session: 6,
            piper_free: true,
            opening: OpeningRule::League,
            dig: LEAGUE_DIG,
            roster: crate::packs::Roster::default(),
            data_dir: None,
            focus_us: FOCUS_US,
            focus_opp: None,
            land_goal_override: None,
            lab_keep: Vec::new(),
            avoid: Vec::new(),
            keep: Vec::new(),
        }
    }
}

impl Rules {
    /// Custom 60-card rules with duplicates allowed (the league through Session 5): the
    /// fixtures of tests written for that format.
    #[cfg(test)]
    pub fn sixty() -> Rules {
        Rules {
            deck_size: 60,
            singleton: false,
            session: 0,
            ..Rules::default()
        }
    }

    pub fn load(path: &Path) -> Rules {
        let mut r: Rules = match fs::read_to_string(path) {
            Ok(t) => serde_json::from_str(&t).unwrap_or_else(|e| {
                // Never silently: a rules.json that stopped parsing (a new field without a
                // default) made every tool and the app play default rules unnoticed.
                eprintln!(
                    "{} couldn't be read ({}); using the default rules.",
                    path.display(),
                    e
                );
                Rules::default()
            }),
            Err(_) => Rules::default(),
        };
        r.data_dir = path.parent().map(Path::to_path_buf);
        r.load_avoid();
        r
    }

    /// Reads the never-use list from `<data dir>/avoid.txt` and the always-keep list from
    /// `keep.txt` (one card per line each).
    pub fn load_avoid(&mut self) {
        let read = |file: &str| -> Vec<String> {
            self.data_dir
                .as_ref()
                .and_then(|d| fs::read_to_string(d.join(file)).ok())
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(String::from)
                .collect()
        };
        self.avoid = read(AVOID_FILE);
        let keep = read(KEEP_FILE);
        for k in &keep {
            if !self.lab_keep.contains(k) {
                self.lab_keep.push(k.clone());
            }
        }
        self.keep = keep;
    }

    /// Adds `name` to the always-keep list (or takes it off) and saves the list. A kept
    /// card comes off the never-use list.
    pub fn set_keep(&mut self, name: &str, keep: bool) -> Result<(), String> {
        let mut names = self.keep.clone();
        names.retain(|n| !n.eq_ignore_ascii_case(name));
        if keep {
            names.push(name.to_string());
            if self.avoids(name) {
                self.set_avoid(name, false)?;
            }
        }
        let dir = self.data_dir.clone().ok_or("no data folder")?;
        let text = format!(
            "# Cards always kept in the deck (one per line): auto-build includes them, nothing cuts them.\n{}\n",
            names.join("\n")
        );
        fs::write(dir.join(KEEP_FILE), text).map_err(|e| e.to_string())?;
        self.lab_keep.retain(|n| !n.eq_ignore_ascii_case(name));
        if keep {
            self.lab_keep.push(name.to_string());
        }
        self.keep = names;
        Ok(())
    }

    /// True when the player always wants `name` in the deck.
    pub fn keeps(&self, name: &str) -> bool {
        self.keep.iter().any(|a| a.eq_ignore_ascii_case(name))
    }

    /// Adds `name` to the never-use list (or takes it off) and saves the list.
    pub fn set_avoid(&mut self, name: &str, avoid: bool) -> Result<(), String> {
        let mut names = self.avoid.clone();
        names.retain(|n| !n.eq_ignore_ascii_case(name));
        if avoid {
            names.push(name.to_string());
            if self.keeps(name) {
                self.set_keep(name, false)?;
            }
        }
        let dir = self.data_dir.clone().ok_or("no data folder")?;
        let text = format!(
            "# Cards never used in a deck (one per line).\n{}\n",
            names.join("\n")
        );
        fs::write(dir.join(AVOID_FILE), text).map_err(|e| e.to_string())?;
        self.avoid = names;
        Ok(())
    }

    /// True when the player never wants `name` in a deck.
    pub fn avoids(&self, name: &str) -> bool {
        self.avoid.iter().any(|a| a.eq_ignore_ascii_case(name))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json + "\n")
            .map_err(|e| format!("could not write {}: {}", path.display(), e))
    }

    /// Cards that go in the library (everything but the commander).
    pub fn main_deck_size(&self) -> u32 {
        if self.commander_counts_toward_size {
            self.deck_size.saturating_sub(1)
        } else {
            self.deck_size
        }
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let parse_bool = |v: &str| match v.to_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Ok(true),
            "false" | "no" | "off" | "0" => Ok(false),
            _ => Err(format!("'{}' is not yes/no", v)),
        };
        let parse_num = |v: &str| {
            v.parse::<u32>()
                .map_err(|_| format!("'{}' is not a number", v))
        };
        match key {
            "deck_size" => self.deck_size = parse_num(value)?,
            "commander_counts_toward_size" => {
                self.commander_counts_toward_size = parse_bool(value)?
            }
            "max_copies" => self.max_copies = parse_num(value)?,
            "unlimited_basics" => self.unlimited_basics = parse_bool(value)?,
            "enforce_color_identity" => self.enforce_color_identity = parse_bool(value)?,
            "enforce_collection" => self.enforce_collection = parse_bool(value)?,
            "starting_life" => self.starting_life = parse_num(value)?,
            "players" => self.players = parse_num(value)?,
            "singleton" => self.singleton = parse_bool(value)?,
            "piper_free" => self.piper_free = parse_bool(value)?,
            // Not part of a session's deck rules: the session stays.
            "opening" => {
                self.opening = match value.to_lowercase().as_str() {
                    "league" => OpeningRule::League,
                    "london" => OpeningRule::London,
                    _ => return Err(format!("'{}' is not league/london", value)),
                };
                return Ok(());
            }
            _ => return Err(format!("unknown rule '{}'", key)),
        }
        // Any manual change means the rules no longer match a league session exactly.
        self.session = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The built-in rules (a new data folder, an unreadable rules.json) are the league's
    /// current format: 75 cards, singleton, Session 6.
    #[test]
    fn default_rules_are_75_card_singleton() {
        let r = Rules::default();
        assert_eq!((r.deck_size, r.singleton, r.session), (75, true, 6));
        assert!(r.commander_counts_toward_size && r.unlimited_basics);
        assert_eq!(crate::analysis::land_goal(&r), 32);
    }

    /// A rules.json saved by an older version (no field added since) still loads with its
    /// settings: one new field without a default made every saved file fall back to the
    /// default rules (singleton off, session 0) without a word.
    #[test]
    fn old_rules_files_still_load() {
        let saved = r#"{"players":4,"deck_size":60,"commander_counts_toward_size":true,
            "max_copies":0,"unlimited_basics":true,"enforce_color_identity":true,
            "enforce_collection":true,"starting_life":30,"singleton":true,"session":6,
            "piper_free":true}"#;
        let r: Rules = serde_json::from_str(saved).expect("an old rules.json parses");
        assert!(r.singleton);
        assert_eq!(r.session, 6);
        assert_eq!((r.opening, r.dig), (OpeningRule::League, LEAGUE_DIG), "the league's opening draw");
        // And what this version writes reads back.
        let back: Rules = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert!(back.singleton && back.session == 6);
    }

    /// The standard mulligan is a setting away, survives saving, and isn't a change of the
    /// session's deck rules.
    #[test]
    fn the_london_mulligan_is_a_setting() {
        let mut r = Rules::default();
        r.set("opening", "London").unwrap();
        assert_eq!((r.opening, r.session), (OpeningRule::London, 6));
        let back: Rules = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!((back.opening, back.dig), (OpeningRule::London, LEAGUE_DIG));
        assert!(r.set("opening", "vancouver").is_err());
        r.set("opening", "league").unwrap();
        assert_eq!(r.opening, OpeningRule::League);
    }

    #[test]
    fn count_lines() {
        assert_eq!(
            parse_count_line("2 Roxxon Brutes"),
            Some((2, "Roxxon Brutes".into()))
        );
        assert_eq!(parse_count_line("3x Web Up"), Some((3, "Web Up".into())));
        assert_eq!(parse_count_line("Red Hulk"), Some((1, "Red Hulk".into())));
        assert_eq!(parse_count_line("# comment"), None);
    }

    #[test]
    fn lookup_is_forgiving() {
        let db = CardDb::new(vec![
            Card {
                name: "Ka-Zar of the Savage Land".into(),
                ..Default::default()
            },
            Card {
                name: "Red Hulk".into(),
                ..Default::default()
            },
            Card {
                name: "Ultron Drone".into(),
                ..Default::default()
            },
            Card {
                name: "Ultron, Artificial Malevolence".into(),
                ..Default::default()
            },
        ]);
        assert!(matches!(db.lookup("kazar"), Lookup::Found(c) if c.name.starts_with("Ka-Zar")));
        assert!(matches!(db.lookup("red hlk"), Lookup::NotFound(v) if v[0].name == "Red Hulk"));
        assert!(matches!(db.lookup("ultron"), Lookup::Ambiguous(v) if v.len() == 2));
        assert!(matches!(db.lookup("ultron drone"), Lookup::Found(_)));
    }
}
