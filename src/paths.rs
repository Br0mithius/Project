//! Where the app keeps its files, plus the card database baked into the program so a lone
//! .exe still works.

use std::path::{Path, PathBuf};

const DEFAULT_CARDS: &str = include_str!("../data/cards.json");
const DEFAULT_COLLECTION: &str = include_str!("../data/collection.txt");
/// The league's real opponents (decks rebuilt from the trade log) shipped with the app,
/// and the date they were made: a newer set replaces the data folder's `table.json` once
/// (the old one is kept as a backup).
const LEAGUE_TABLE: &str = include_str!("../league_data/table.json");
pub const LEAGUE_DATA_VERSION: &str =
    "2026-12-13 no planeswalkers in opponent decks; Will and Drake burst cards";

/// Finds the folder holding cards.json: `--data <dir>`, `./data`, `data` next to the
/// program, or the source tree's `data` (debug builds). If none exist, creates `data`
/// next to the program from the built-in copies.
pub fn data_dir(args: &[String]) -> PathBuf {
    if let Some(i) = args.iter().position(|a| a == "--data") {
        if let Some(d) = args.get(i + 1) {
            return PathBuf::from(d);
        }
    }
    let local = PathBuf::from("data");
    if crate::vfs::exists(local.join("cards.json")) {
        ensure_collection(&local);
        seed_league_data(&local);
        return local;
    }
    let beside_exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("data")));
    if let Some(d) = &beside_exe {
        if crate::vfs::exists(d.join("cards.json")) {
            refresh_card_database(d);
            ensure_collection(d);
            seed_league_data(d);
            return d.clone();
        }
    }
    // Development builds (`cargo run` from elsewhere) use the source tree's data.
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    if cfg!(debug_assertions) && source.join("cards.json").exists() {
        return source;
    }
    let target = beside_exe.unwrap_or(local);
    let _ = crate::vfs::create_dir_all(&target);
    let _ = crate::vfs::write(target.join("cards.json"), DEFAULT_CARDS);
    ensure_collection(&target);
    target
}

/// The web build's data folder: in memory (`vfs`), filled from the copies compiled into the
/// program each time the page opens. The user's own small files (pool, decks, rules,
/// settings) come back from the browser's storage; a large file (the league table) that
/// the storage can't hold is installed again.
#[cfg(target_arch = "wasm32")]
pub fn web_data_dir() -> PathBuf {
    let dir = PathBuf::from("/app/data");
    let _ = crate::vfs::write(dir.join("cards.json"), DEFAULT_CARDS);
    let _ = crate::vfs::write(
        dir.join(crate::playtest::simvalues::DEFAULT_FILE),
        include_str!("../data/sim_card_values_default.tsv"),
    );
    ensure_collection(&dir);
    if !crate::vfs::exists(dir.join("table.json")) {
        let _ = crate::vfs::remove_file(dir.join(".league_data_version"));
    }
    seed_league_data(&dir);
    dir
}

/// The owner's pool as an earlier version shipped it (before his Reality Fracture packs):
/// a data folder holding exactly this is brought up to date.
const EARLIER_COLLECTIONS: [&str; 1] =
    [include_str!("../league_data/brom_pool_before_reality_fracture.txt")];

/// Writes the shipped pool (the owner's league pool, with its how-to header) if there isn't
/// one yet, and replaces only a pool that is the empty starter (no card lines) or exactly an
/// earlier shipped pool. Any other pool is the user's own and is never touched. The old file
/// is kept first as `collection.before-update.txt` (`...-2.txt` and on if that exists), and
/// nothing is written unless that copy succeeded.
fn ensure_collection(dir: &Path) {
    let path = dir.join("collection.txt");
    let Ok(text) = crate::vfs::read_to_string(&path) else {
        let _ = crate::vfs::write(&path, DEFAULT_COLLECTION);
        return;
    };
    let counts = |t: &str| {
        let mut m: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
        for (n, name) in t.lines().filter_map(crate::db::parse_count_line) {
            *m.entry(name).or_insert(0) += n;
        }
        m
    };
    let have = counts(&text);
    let replace = have.is_empty() || EARLIER_COLLECTIONS.iter().any(|e| counts(e) == have);
    if !replace || have == counts(DEFAULT_COLLECTION) {
        return;
    }
    let backup = (1..1000)
        .map(|k| {
            dir.join(if k == 1 {
                "collection.before-update.txt".to_string()
            } else {
                format!("collection.before-update-{k}.txt")
            })
        })
        .find(|p| !crate::vfs::exists(p));
    if let Some(b) = backup {
        if crate::vfs::copy(&path, &b).is_ok() {
            let _ = crate::vfs::write(&path, DEFAULT_COLLECTION);
        }
    }
}

/// A newer program version may ship more cards than the copy on disk; add any it lacks
/// without touching cards the user typed in.
fn refresh_card_database(dir: &Path) {
    let path = dir.join("cards.json");
    let Ok(text) = crate::vfs::read_to_string(&path) else {
        return;
    };
    let Ok(mut on_disk) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else {
        return;
    };
    let Ok(built_in) = serde_json::from_str::<Vec<serde_json::Value>>(DEFAULT_CARDS) else {
        return;
    };
    let have: std::collections::HashSet<String> = on_disk
        .iter()
        .filter_map(|c| c["name"].as_str().map(String::from))
        .collect();
    let before = on_disk.len();
    on_disk.extend(
        built_in
            .into_iter()
            .filter(|c| c["name"].as_str().is_some_and(|n| !have.contains(n))),
    );
    if on_disk.len() > before {
        if let Ok(json) = serde_json::to_string_pretty(&on_disk) {
            let _ = crate::vfs::write(&path, json + "\n");
        }
    }
}

/// Decks live next to the data folder: <project>/decks.
pub fn decks_dir(data_dir: &Path) -> PathBuf {
    data_dir
        .parent()
        .map(|p| p.join("decks"))
        .unwrap_or_else(|| PathBuf::from("decks"))
}

/// Card images are saved once in an `images` folder next to the program (beside
/// `data` and `decks`) and reused from there.
pub fn images_dir(data_dir: &Path) -> PathBuf {
    data_dir
        .parent()
        .map(|p| p.join("images"))
        .unwrap_or_else(|| PathBuf::from("images"))
}

/// Installs the shipped league opponents into `dir/table.json` when they are newer than
/// the ones installed before (a stamp file records the version). The table it replaces is
/// kept as `table.before-update.json`. Returns true when it installed them.
pub fn seed_league_data(dir: &Path) -> bool {
    let stamp = dir.join(".league_data_version");
    if crate::vfs::read_to_string(&stamp).is_ok_and(|v| v.trim() == LEAGUE_DATA_VERSION) {
        return false;
    }
    let table = dir.join("table.json");
    if crate::vfs::exists(&table) {
        let _ = crate::vfs::copy(&table, dir.join("table.before-update.json"));
    }
    if crate::vfs::write(&table, LEAGUE_TABLE).is_err() {
        return false;
    }
    let _ = crate::vfs::write(&stamp, LEAGUE_DATA_VERSION);
    true
}

#[cfg(test)]
mod league_data_tests {
    use super::*;

    /// The shipped pool is the owner's (league_data's copy); only the empty starter or an
    /// earlier shipped pool is replaced.
    #[test]
    fn shipped_pool_is_the_owners_and_updates_older_copies() {
        let lines = |t: &str| {
            let mut v: Vec<(u32, String)> =
                t.lines().filter_map(crate::db::parse_count_line).collect();
            v.sort_by(|a, b| a.1.cmp(&b.1));
            v
        };
        let league = include_str!("../league_data/brom_pool_after_round4.txt");
        assert_eq!(lines(DEFAULT_COLLECTION), lines(league));
        assert!(lines(DEFAULT_COLLECTION).iter().any(|(_, n)| n == "Saheeli, Jewel of Avishkar"));
        let dir = std::env::temp_dir().join(format!("msh_pool_{}", std::process::id()));
        let _ = crate::vfs::create_dir_all(&dir);
        let path = dir.join("collection.txt");
        // The empty starter and the owner's earlier shipped pool are updated, with a backup.
        crate::vfs::write(&path, "# my pool\n").unwrap();
        ensure_collection(&dir);
        assert_eq!(crate::vfs::read_to_string(&path).unwrap(), DEFAULT_COLLECTION);
        assert!(dir.join("collection.before-update.txt").exists());
        crate::vfs::write(&path, EARLIER_COLLECTIONS[0]).unwrap();
        ensure_collection(&dir);
        assert_eq!(crate::vfs::read_to_string(&path).unwrap(), DEFAULT_COLLECTION);
        assert!(dir.join("collection.before-update-2.txt").exists());
        // Anyone else's pool, even one made only of the owner's cards, is left alone.
        crate::vfs::write(&path, "1 Sol Ring\n1 Doctor Doom\n").unwrap();
        ensure_collection(&dir);
        assert_eq!(crate::vfs::read_to_string(&path).unwrap(), "1 Sol Ring\n1 Doctor Doom\n");
        let _ = crate::vfs::remove_dir_all(&dir);
    }

    #[test]
    fn league_table_installs_once_and_keeps_a_backup() {
        let dir = std::env::temp_dir().join(format!("msh_league_seed_{}", std::process::id()));
        let _ = crate::vfs::remove_dir_all(&dir);
        crate::vfs::create_dir_all(&dir).unwrap();
        crate::vfs::write(dir.join("table.json"), "{\"opponents\":[]}").unwrap();
        assert!(seed_league_data(&dir));
        let t: crate::table::Table =
            serde_json::from_str(&crate::vfs::read_to_string(dir.join("table.json")).unwrap())
                .unwrap();
        assert!(
            t.opponents.len() >= 8,
            "the shipped table has every league opponent"
        );
        assert!(dir.join("table.before-update.json").exists());
        // A second start leaves the user's edits alone.
        crate::vfs::write(dir.join("table.json"), "{\"opponents\":[]}").unwrap();
        assert!(!seed_league_data(&dir));
        let _ = crate::vfs::remove_dir_all(&dir);
    }
}
