//! New Magic sets kept apart from the league's cards. Each lives in its own file
//! (`data/sets/<CODE>.json`, written by `examples/set_import.rs`) and stays out of the card
//! database, so out of every pool, deck, build and game, until the data folder has a
//! `sets_on.txt` naming its code. Without that file nothing here changes anything.

use crate::card::Card;
use crate::vfs as fs;
use std::path::Path;

// `BUILT_IN: &[(code, cards, tokens)]` and `INDEX`, from data/sets (build.rs): the app and the
// web build carry the sets without extra files.
include!(concat!(env!("OUT_DIR"), "/extra_sets.rs"));

/// The file in the data folder that names the sets that are on, one code a line.
pub const ON_FILE: &str = "sets_on.txt";

#[derive(Debug, Clone, PartialEq)]
pub struct SetInfo {
    pub code: String,
    pub name: String,
    /// "2026-11-13"
    pub released: String,
    /// The day its cards were fetched.
    pub fetched: String,
}

impl SetInfo {
    /// Fetched before the set was out: only previewed cards, and their text may change.
    pub fn is_preview(&self) -> bool {
        self.fetched < self.released
    }
}

/// The compiled-in name of a new set.
pub fn name(code: &str) -> Option<&'static str> {
    static SETS: std::sync::OnceLock<Vec<SetInfo>> = std::sync::OnceLock::new();
    SETS.get_or_init(|| parse_index(INDEX))
        .iter()
        .find(|s| s.code == code)
        .map(|s| s.name.as_str())
}

pub fn parse_index(text: &str) -> Vec<SetInfo> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').map(str::trim).collect();
            (f.len() >= 4 && !f[0].is_empty()).then(|| SetInfo {
                code: f[0].to_uppercase(),
                name: f[1].into(),
                released: f[2].into(),
                fetched: f[3].into(),
            })
        })
        .collect()
}

/// Every new set there are cards for, on or off, oldest first.
pub fn known(data_dir: &Path) -> Vec<SetInfo> {
    let mut out = fs::read_to_string(data_dir.join("sets").join("index.tsv"))
        .map(|t| parse_index(&t))
        .unwrap_or_default();
    for s in parse_index(INDEX) {
        if !out.iter().any(|x| x.code == s.code) {
            out.push(s);
        }
    }
    out.sort_by(|a, b| (&a.released, &a.code).cmp(&(&b.released, &b.code)));
    out
}

/// Codes of the sets that are on (none without a `sets_on.txt`).
pub fn enabled(data_dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in fs::read_to_string(data_dir.join(ON_FILE)).unwrap_or_default().lines() {
        let code = l.split('#').next().unwrap_or("").trim().to_uppercase();
        if !code.is_empty() && !out.contains(&code) {
            out.push(code);
        }
    }
    out
}

/// Turns a set on or off for this data folder. Reload the card database afterwards.
pub fn set_enabled(data_dir: &Path, code: &str, on: bool) -> Result<(), String> {
    let code = code.trim().to_uppercase();
    if on && !known(data_dir).iter().any(|s| s.code == code) {
        return Err(format!("No cards for a set with the code {}.", code));
    }
    let mut codes = enabled(data_dir);
    codes.retain(|c| *c != code);
    if on {
        codes.push(code);
    }
    let path = data_dir.join(ON_FILE);
    if codes.is_empty() && !fs::exists(&path) {
        return Ok(());
    }
    // All off is an empty file, not no file: the web version's workers get the page's files
    // but not its deletions.
    fs::write(&path, codes.iter().map(|c| format!("{c}\n")).collect::<String>())
        .map_err(|e| format!("could not change {}: {}", path.display(), e))
}

/// A file of the set: the data folder's copy, else the one compiled in.
fn file(data_dir: &Path, code: &str, ext: &str, built_in: fn(&(&str, &'static str, &'static str)) -> &'static str) -> Option<String> {
    fs::read_to_string(data_dir.join("sets").join(format!("{}.{}", code, ext)))
        .ok()
        .or_else(|| BUILT_IN.iter().find(|s| s.0 == code).map(|s| built_in(s).to_string()))
}

/// The set's cards, on or off.
pub fn cards(data_dir: &Path, code: &str) -> Result<Vec<Card>, String> {
    let text = file(data_dir, code, "json", |s| s.1)
        .ok_or_else(|| format!("no cards for the set {} (data/sets/{}.json)", code, code))?;
    serde_json::from_str(&text).map_err(|e| format!("could not parse the set {}: {}", code, e))
}

/// The set's token art, in the format of `data/token_art.tsv` ("" if it has none).
pub fn token_art(data_dir: &Path, code: &str) -> String {
    file(data_dir, code, "tokens.tsv", |s| s.2).unwrap_or_default()
}

/// Adds the cards of the sets `codes` to `cards`. A card that is already there (a
/// reprint) keeps the copy it has. Returns the codes that were added.
pub fn add(
    data_dir: &Path,
    codes: &[String],
    cards: &mut Vec<Card>,
) -> Result<Vec<String>, String> {
    let mut on = Vec::new();
    if codes.is_empty() {
        return Ok(on);
    }
    let mut have: std::collections::HashSet<String> =
        cards.iter().map(|c| crate::db::normalize(&c.name)).collect();
    for code in codes {
        for c in self::cards(data_dir, code)? {
            // (The database adds its own basic lands.)
            if !c.is_basic() && have.insert(crate::db::normalize(&c.name)) {
                cards.push(c);
            }
        }
        on.push(code.clone());
    }
    Ok(on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::CardDb;

    fn base() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
    }

    /// A data folder with the shipped cards and one made-up set, XYZ.
    fn folder(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("clo_sets_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sets")).unwrap();
        std::fs::copy(base().join("cards.json"), dir.join("cards.json")).unwrap();
        std::fs::write(
            dir.join("sets/index.tsv"),
            "# code\nXYZ\tMade Up\t2027-02-05\t2026-12-24\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("sets/XYZ.json"),
            r#"[{"name":"Zz Test Ensign","type_line":"Creature — Human","set":"XYZ","rarity":"common"},
                {"name":"Forest","type_line":"Basic Land — Forest","set":"XYZ"},
                {"name":"A.I.M. Labs","type_line":"Land","oracle_text":"changed","set":"XYZ","rarity":"common"}]"#,
        )
        .unwrap();
        dir
    }

    fn json(db: &CardDb) -> String {
        serde_json::to_string(&db.cards).unwrap()
    }

    /// The shipped data folder has no new set on, and no card of one in the league's file.
    #[test]
    fn new_sets_are_off_as_shipped() {
        assert!(enabled(&base()).is_empty());
        let db = CardDb::load(&base().join("cards.json")).unwrap();
        assert!(db.extra_sets.is_empty());
        for s in known(&base()) {
            assert!(!db.cards.iter().any(|c| c.set == s.code), "{} is on", s.code);
            let cards = cards(&base(), &s.code).unwrap();
            assert!(!cards.is_empty());
            assert!(cards.iter().all(|c| c.set == s.code), "{}: every card names its set", s.code);
        }
    }

    /// Off: exactly the database without the set. On: its new cards only, and a reprint
    /// keeps the league's copy. Off again: as before.
    #[test]
    fn a_set_is_in_the_database_only_while_it_is_on() {
        let dir = folder("switch");
        let path = dir.join("cards.json");
        let plain = json(&CardDb::load(&base().join("cards.json")).unwrap());
        assert_eq!(json(&CardDb::load(&path).unwrap()), plain);
        assert!(known(&dir).iter().find(|s| s.code == "XYZ").unwrap().is_preview());
        assert!(set_enabled(&dir, "NOPE", true).is_err());
        set_enabled(&dir, "xyz", true).unwrap();
        let on = CardDb::load(&path).unwrap();
        assert_eq!(on.extra_sets, ["XYZ"]);
        assert_eq!(on.get("Zz Test Ensign").unwrap().set, "XYZ");
        assert_eq!(on.get("A.I.M. Labs").unwrap().set, "MSH");
        assert_eq!(on.get("Forest").unwrap().set, "");
        // A test can ask for a set without the file.
        let _ = std::fs::remove_file(dir.join(ON_FILE));
        let with = CardDb::load_with_sets(&path, &["XYZ"]).unwrap();
        assert_eq!(json(&with), json(&on));
        // Saving the database (a card typed in by hand) leaves the set in its own file.
        on.save(&path).unwrap();
        set_enabled(&dir, "XYZ", false).unwrap();
        assert!(enabled(&dir).is_empty());
        assert_eq!(json(&CardDb::load(&path).unwrap()), plain);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
