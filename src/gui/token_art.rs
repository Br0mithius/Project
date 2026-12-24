//! Card art for tokens on the Play table. The engine knows a token only by what it is (a
//! 1/1 white Soldier, a Treasure), so each token is matched to a Scryfall token printing
//! from `data/token_art.tsv`: the printings each card in the database creates (Scryfall's
//! own links from a card to its tokens), with the token's types, size, colours and
//! keywords. A token whose maker is on its controller's side of the table (on the
//! battlefield, in the command zone, graveyard or exile) gets that card's printing; the
//! rest match on type, then size and keywords. No match: a plain token frame.
//!
//! Display only: nothing here changes a game.

use crate::card::Card;
use crate::playtest::human::{GameView, PermView};
use std::collections::HashMap;

static WITH_SETS: std::sync::Mutex<Option<&'static TokenArtDb>> = std::sync::Mutex::new(None);

const DATA: &str = include_str!("../../data/token_art.tsv");

/// One Scryfall token printing.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenArt {
    /// Scryfall's set code ("tmsh") and collector number.
    pub set: String,
    pub number: String,
    pub name: String,
    pub type_line: String,
    pub power: Option<i16>,
    pub toughness: Option<i16>,
    /// "W", "BG"...
    pub colors: String,
    pub keywords: Vec<String>,
}

impl TokenArt {
    /// The subtypes after the dash, lower case ("cat soldier" -> ["cat", "soldier"]).
    fn subtypes(&self) -> Vec<String> {
        self.type_line
            .split('—')
            .nth(1)
            .map(|s| s.split_whitespace().map(|w| w.to_lowercase()).collect())
            .unwrap_or_default()
    }

    fn is_creature(&self) -> bool {
        self.type_line.contains("Creature")
    }
}

/// The token printings and which cards make which.
#[derive(Debug, Default)]
pub struct TokenArtDb {
    arts: Vec<TokenArt>,
    /// Card name (front face) -> indexes into `arts`.
    by_card: HashMap<String, Vec<usize>>,
}

impl TokenArtDb {
    /// The shipped table, with the art of the new sets that are on (`use_sets`).
    pub fn shipped() -> &'static TokenArtDb {
        if let Some(db) = *WITH_SETS.lock().unwrap() {
            return db;
        }
        static DB: std::sync::OnceLock<TokenArtDb> = std::sync::OnceLock::new();
        DB.get_or_init(|| TokenArtDb::parse(DATA))
    }

    /// Adds the token art of these new sets (none: the shipped table alone). Called when the
    /// card database is loaded. (A table is kept for the program's life: a few KB a switch.)
    pub fn use_sets(data_dir: &std::path::Path, codes: &[String]) {
        let extra: String =
            codes.iter().map(|c| crate::sets::token_art(data_dir, c)).collect::<Vec<_>>().join("\n");
        *WITH_SETS.lock().unwrap() = (!extra.trim().is_empty())
            .then(|| &*Box::leak(Box::new(TokenArtDb::parse(&format!("{DATA}\n{extra}")))));
    }

    pub fn parse(text: &str) -> TokenArtDb {
        let mut db = TokenArtDb::default();
        let mut at: HashMap<String, usize> = HashMap::new();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f.first() {
                Some(&"T") if f.len() >= 3 => {
                    let Some((set, number)) = f[1].split_once('/') else {
                        continue;
                    };
                    let get = |k: usize| f.get(k).copied().unwrap_or("").trim();
                    at.insert(f[1].to_string(), db.arts.len());
                    db.arts.push(TokenArt {
                        set: set.to_string(),
                        number: number.to_string(),
                        name: get(2).to_string(),
                        type_line: get(3).to_string(),
                        power: get(4).parse().ok(),
                        toughness: get(5).parse().ok(),
                        colors: get(6).to_string(),
                        keywords: get(7)
                            .split(',')
                            .filter(|k| !k.is_empty())
                            .map(|k| k.to_lowercase())
                            .collect(),
                    });
                }
                Some(&"C") if f.len() >= 3 => {
                    if let Some(&k) = at.get(f[2]) {
                        let v = db.by_card.entry(f[1].to_string()).or_default();
                        if !v.contains(&k) {
                            v.push(k);
                        }
                    }
                }
                _ => {}
            }
        }
        db
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.arts.len()
    }

    pub fn get(&self, k: usize) -> Option<&TokenArt> {
        self.arts.get(k)
    }

    /// The printings this card makes.
    pub fn made_by(&self, card: &str) -> &[usize] {
        let front = card.split(" // ").next().unwrap_or(card);
        self.by_card.get(front).map_or(&[], |v| v.as_slice())
    }

    /// The best printing for a token on the table. `own`: cards on its controller's side
    /// that could have made it; `others`: the rest of the table's (a token given to an
    /// opponent: Beast Within, Pongify).
    pub fn find(&self, x: &PermView, own: &[String], others: &[String]) -> Option<usize> {
        let kind = token_kind(&x.name)?;
        let kind_l = kind.to_lowercase();
        let base_p = x.p - x.counters;
        let base_t = x.t - x.counters;
        let kws: Vec<String> = x
            .keywords
            .split(|c: char| c == ',' || c == ';')
            .map(|k| k.trim().to_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        let mut best: Option<(i32, usize)> = None;
        for (k, a) in self.arts.iter().enumerate() {
            let fits = if kind_l == "land" {
                a.type_line.contains("Land")
            } else if x.creature {
                a.is_creature()
                    && (a.subtypes().contains(&kind_l) || a.name.eq_ignore_ascii_case(kind))
            } else {
                !a.is_creature()
                    && (a.name.eq_ignore_ascii_case(kind)
                        || a.subtypes().contains(&kind_l)
                        || kind_l == "equipment" && a.type_line.contains("Equipment"))
            };
            if !fits {
                continue;
            }
            let mut score = 0;
            if own.iter().any(|c| self.made_by(c).contains(&k)) {
                score += 100;
            } else if others.iter().any(|c| self.made_by(c).contains(&k)) {
                score += 40;
            } else if a.type_line.contains("Legendary") {
                // A named one-off (The Void, Galactus) only with its maker in sight.
                continue;
            }
            if x.creature {
                // The engine names a token by one of its creature types, not always the
                // printed first ("Cat Beast" can be a "Beast token").
                if a.subtypes().contains(&kind_l) {
                    score += 8;
                } else {
                    score -= 20;
                }
                // A maker in sight doesn't mean it made this one: the size must fit too.
                if a.power == Some(base_p) && a.toughness == Some(base_t) {
                    score += 12;
                } else if a.power == Some(x.p) && a.toughness == Some(x.t) {
                    score += 6;
                } else if a.power.is_some() {
                    score -= 90;
                }
                for kw in &a.keywords {
                    // Ability words on the printing ("landfall", "surveil") aren't
                    // keywords the engine lists.
                    if kws.iter().any(|w| w.contains(kw.as_str())) {
                        score += 3;
                    }
                }
                score -= kws
                    .iter()
                    .filter(|w| !a.keywords.iter().any(|kw| w.contains(kw.as_str())))
                    .count() as i32;
            }
            // A plain name ("Soldier") over a legendary one ("Redwing") on a tie.
            if a.name.eq_ignore_ascii_case(kind) {
                score += 1;
            }
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, k));
            }
        }
        best.map(|(_, k)| k)
    }

    /// Picks a printing for a token, with the possible makers read off the table.
    pub fn find_on_table(&self, v: &GameView, x: &PermView) -> Option<usize> {
        let (own, others) = makers(v, x.ctrl);
        self.find(x, &own, &others)
    }
}

/// What kind of token a permanent's name says it is: "Soldier token" -> "Soldier",
/// "Treasure" -> "Treasure". Not a token name: None.
pub fn token_kind(name: &str) -> Option<&str> {
    if let Some(k) = name.strip_suffix(" token") {
        return Some(k);
    }
    const KINDS: [&str; 10] = [
        "Treasure",
        "Food",
        "Clue",
        "Map",
        "Blood",
        "Jace",
        "Army",
        "Germ",
        "Heartwood",
        "Lotus",
    ];
    KINDS.iter().copied().find(|k| *k == name)
}

/// Card names on `p`'s side of the table (battlefield, command zone, graveyard, exile),
/// and everyone else's.
fn makers(v: &GameView, p: usize) -> (Vec<String>, Vec<String>) {
    let mut own = Vec::new();
    let mut others = Vec::new();
    for x in v.perms.iter().filter(|x| !x.token) {
        if x.ctrl == p || x.owner == p {
            own.push(x.name.clone());
        } else {
            others.push(x.name.clone());
        }
    }
    for (k, pl) in v.players.iter().enumerate() {
        let names = pl
            .command
            .iter()
            .map(|c| c.0.clone())
            .chain(pl.graveyard.iter().cloned())
            .chain(pl.exile.iter().cloned());
        if k == p {
            own.extend(names);
        } else {
            others.extend(names);
        }
    }
    (own, others)
}

/// The card to draw for a token: its printing's set and number (so the image loader
/// fetches the right scan), type line and colours, with the token's size now.
pub fn token_card(x: &PermView, art: Option<&TokenArt>) -> Card {
    let kind = token_kind(&x.name).unwrap_or(&x.name);
    let (name, type_line, colors, set, number) = match art {
        Some(a) => (
            a.name.clone(),
            a.type_line.clone(),
            a.colors.chars().map(|c| c.to_string()).collect(),
            a.set.clone(),
            Some(a.number.clone()),
        ),
        None => (
            kind.to_string(),
            if x.creature {
                format!("Token Creature — {}", kind)
            } else if x.land {
                "Token Land".to_string()
            } else {
                format!("Token Artifact — {}", kind)
            },
            Vec::new(),
            String::new(),
            None,
        ),
    };
    Card {
        name,
        type_line,
        power: x.creature.then(|| x.p.to_string()),
        toughness: x.creature.then(|| x.t.to_string()),
        oracle_text: x.keywords.clone(),
        color_identity: colors,
        set,
        collector_number: number,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perm(name: &str, p: i16, t: i16, creature: bool, kw: &str) -> PermView {
        PermView {
            name: name.into(),
            p,
            t,
            creature,
            token: true,
            keywords: kw.into(),
            ..Default::default()
        }
    }

    #[test]
    fn shipped_table_parses() {
        let db = TokenArtDb::shipped();
        assert!(db.len() >= 80, "{} printings", db.len());
        assert!(!db.made_by("Pet Avengers").is_empty());
        assert!(!db.made_by("Heartwood Crafter").is_empty());
    }

    #[test]
    fn maker_on_the_table_picks_its_printing() {
        let db = TokenArtDb::shipped();
        let x = perm("Soldier token", 1, 1, true, "");
        // Black Panther makes MSH Soldiers; Heroic Reinforcements makes FDN ones.
        let k = db
            .find(&x, &["Black Panther, Vanguard".into()], &[])
            .unwrap();
        assert_eq!(db.get(k).unwrap().set, "tmsh");
        let k = db.find(&x, &["Heroic Reinforcements".into()], &[]).unwrap();
        assert_eq!(db.get(k).unwrap().set, "tfdn");
    }

    #[test]
    fn size_and_keywords_break_ties() {
        let db = TokenArtDb::shipped();
        // No maker known: a 4/4 flying Dragon is the FDN 4/4, not a 5/5 or 6/6.
        let k = db
            .find(&perm("Dragon token", 4, 4, true, "flying"), &[], &[])
            .unwrap();
        let a = db.get(k).unwrap();
        assert_eq!((a.power, a.toughness), (Some(4), Some(4)));
        // A 1/1 lifelink Cat over the plain 1/1 Cat.
        let k = db
            .find(&perm("Cat token", 1, 1, true, "lifelink"), &[], &[])
            .unwrap();
        assert_eq!(db.get(k).unwrap().keywords, vec!["lifelink".to_string()]);
        // Pumped by +1/+1 counters: matched on its printed size.
        let mut x = perm("Beast token", 5, 5, true, "trample");
        x.counters = 1;
        let k = db.find(&x, &[], &[]).unwrap();
        assert_eq!(db.get(k).unwrap().power, Some(4));
    }

    #[test]
    fn artifacts_match_by_name() {
        let db = TokenArtDb::shipped();
        for kind in ["Treasure", "Food", "Clue", "Heartwood", "Lotus"] {
            let k = db.find(&perm(kind, 0, 0, false, ""), &[], &[]);
            assert_eq!(db.get(k.unwrap()).unwrap().name, kind, "{}", kind);
        }
        let k = db
            .find(&perm("Equipment token", 0, 0, false, ""), &[], &[])
            .unwrap();
        assert!(db.get(k).unwrap().type_line.contains("Equipment"));
        // Nothing printed for these: a plain frame.
        assert_eq!(db.find(&perm("Germ", 0, 0, true, ""), &[], &[]), None);
        assert_eq!(db.find(&perm("Sol Ring", 0, 0, false, ""), &[], &[]), None);
    }

    #[test]
    fn token_card_carries_the_printing() {
        let db = TokenArtDb::shipped();
        // A 1/1 Soldier grown by a counter: matched on its printed size, drawn at 2/2.
        let mut x = perm("Soldier token", 2, 2, true, "");
        x.counters = 1;
        let k = db
            .find(&x, &["Black Panther, Vanguard".into()], &[])
            .unwrap();
        let c = token_card(&x, db.get(k));
        assert_eq!(c.set, "tmsh");
        assert_eq!(c.collector_number.as_deref(), Some("23"));
        assert_eq!(c.power.as_deref(), Some("2"));
        assert_eq!(c.color_identity, vec!["W".to_string()]);
        let plain = token_card(&perm("Germ", 0, 0, true, ""), None);
        assert_eq!(plain.type_line, "Token Creature — Germ");
        assert!(plain.collector_number.is_none());
    }

    /// Bot-played games of the league's peer decks: every token on the table at one of
    /// the human seat's questions, and whether it got a printing. Prints the misses
    /// (`cargo test token_art -- --nocapture`).
    #[test]
    fn tokens_in_league_games_get_art() {
        use crate::playtest::human::{Answer, FnIo, PlayOptions, Setup, play_with};
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let cards = crate::db::CardDb::load(&dir.join("cards.json")).unwrap();
        let decks = crate::table::peer_decks(&cards);
        assert!(decks.len() >= 8);
        let seen: std::rc::Rc<std::cell::RefCell<HashMap<u32, (String, Option<usize>)>>> =
            Default::default();
        let mut found: HashMap<(String, usize), usize> = HashMap::new();
        let mut missed: HashMap<String, usize> = HashMap::new();
        let arts = TokenArtDb::shipped();
        for game in 0..decks.len() {
            let pick: Vec<_> = (0..4)
                .map(|k| &decks[(game + k * 3) % decks.len()])
                .collect();
            let setup = Setup {
                seed: 900 + game as u64,
                seat: 0,
                opts: PlayOptions::default(),
                rules: crate::db::Rules::default(),
                decks: pick.iter().map(|d| (d.name.clone(), d.to_text())).collect(),
                looked: Default::default(),
            };
            seen.borrow_mut().clear();
            let s2 = seen.clone();
            let io = FnIo::new(move |_, v| {
                for x in v.perms.iter().filter(|x| x.token) {
                    s2.borrow_mut()
                        .entry(x.id)
                        .or_insert_with(|| (x.name.clone(), arts.find_on_table(v, x)));
                }
                Answer::Auto
            });
            play_with(&setup, &cards, Box::new(io));
            for (name, art) in seen.borrow().values() {
                // A copy of a card draws that card.
                let copy = name
                    .strip_suffix(" token")
                    .is_some_and(|n| cards.get(n).is_some());
                match art {
                    Some(k) => *found.entry((name.clone(), *k)).or_default() += 1,
                    None if copy => {}
                    None => *missed.entry(name.clone()).or_default() += 1,
                }
            }
        }
        let hit: usize = found.values().sum();
        let miss: usize = missed.values().sum();
        for ((name, k), n) in &found {
            let a = arts.get(*k).unwrap();
            println!(
                "{:4}  {:24} -> {} {} ({}/{})",
                n, name, a.name, a.type_line, a.set, a.number
            );
        }
        for (name, n) in &missed {
            println!("{:4}  {:24} -> no printing", n, name);
        }
        println!("tokens with art: {} of {}", hit, hit + miss);
        assert!(hit > 0);
        assert!(
            hit * 10 >= (hit + miss) * 9,
            "{} of {} tokens got art",
            hit,
            hit + miss
        );
    }
}
