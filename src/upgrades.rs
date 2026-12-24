//! Cards you don't have yet that would make your current deck better and could come in the
//! league packs still to be opened, with the odds. (What to buy with Value Points now is
//! `picks`.) Also the saved Public Pool list and the cards in it that can't be claimed.

use crate::card::Card;
use crate::db::{CardDb, Collection, Rules};
use crate::deck::Deck;
use crate::picks::{Judge, Origin, Tested};
use crate::packs::{chance_per_pack, packs_to_come, season_packs, spread_odds};

/// Players at your draft table (§2: drafts happen within your seeded 4-player table).
pub const TABLE_PLAYERS: u32 = 4;

/// A card that could come in packs still to be handed out.
#[derive(Debug, Clone)]
pub struct Upgrade {
    pub card: Card,
    /// Win-rate points the deck would gain with it (`picks::Judge`).
    pub gain: f32,
    pub replaces: String,
    pub reasons: Vec<String>,
    pub set_name: &'static str,
    /// Packs of that set you still get (0 = only other players open it).
    pub packs: u32,
    /// First session the card could be in your deck.
    pub usable_from: u32,
    /// Chance you open at least one.
    pub you: f32,
    /// Chance it's opened at your 4-player draft table (so it's in your draft).
    pub table: f32,
    /// Chance anyone in the league opens one (it could then reach the pool).
    pub league: f32,
}

/// The least gain worth listing, in win-rate points.
const MIN_GAIN: f32 = 0.1;

/// Cards Mana Mixer lists in the trade pool that can't actually be claimed (taken as Shop
/// purchases while still listed): `data/unavailable.txt`, one name per line.
pub const UNAVAILABLE_FILE: &str = "unavailable.txt";

/// The names in `data/unavailable.txt`.
pub fn unavailable(data_dir: &std::path::Path) -> Vec<String> {
    crate::vfs::read_to_string(data_dir.join(UNAVAILABLE_FILE))
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            l.trim_start_matches(|c: char| c.is_ascii_digit())
                .trim()
                .to_string()
        })
        .collect()
}

/// Marks a card as not claimable (kept in `data/unavailable.txt`).
pub fn mark_unavailable(data_dir: &std::path::Path, name: &str) -> std::io::Result<()> {
    let mut names = unavailable(data_dir);
    if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
        names.push(name.to_string());
    }
    let mut out = String::from(
        "# Listed in the trade pool but not claimable (e.g. taken as Shop purchases). One per line.\n",
    );
    for n in names {
        out += &n;
        out.push('\n');
    }
    crate::vfs::write(data_dir.join(UNAVAILABLE_FILE), out)
}

/// Takes a card off that list again.
pub fn mark_available(data_dir: &std::path::Path, name: &str) -> std::io::Result<()> {
    let text = crate::vfs::read_to_string(data_dir.join(UNAVAILABLE_FILE)).unwrap_or_default();
    let keep: Vec<&str> = text
        .lines()
        .filter(|l| {
            let n = l.trim().trim_start_matches(|c: char| c.is_ascii_digit()).trim();
            !n.eq_ignore_ascii_case(name)
        })
        .collect();
    crate::vfs::write(data_dir.join(UNAVAILABLE_FILE), keep.join("\n") + "\n")
}

/// The Public Pool list saved from Mana Mixer (`data/public_pool.txt`), without the cards
/// marked unavailable.
pub fn load_public_pool(data_dir: &std::path::Path) -> Collection {
    let path = data_dir.join("public_pool.txt");
    let c = Collection::load(&path)
        .unwrap_or_else(|_| Collection::new(path.clone(), Default::default()));
    let gone = unavailable(data_dir);
    // Rebuilt (not edited in place): ownership lookups use the collection's index.
    c.filtered(|k| !gone.iter().any(|g| g.eq_ignore_ascii_case(k)))
}

/// Saves a pasted Public Pool list (any format the pool import reads).
pub fn save_public_pool(data_dir: &std::path::Path, text: &str) -> Result<usize, String> {
    let lines = crate::league::parse_import(text);
    let mut out = format!(
        "# The league's Public Pool, copied from Mana Mixer on {}.\n",
        crate::ratings::today()
    );
    for l in &lines {
        out += &format!("{} {}\n", l.count, l.name);
    }
    crate::vfs::write(data_dir.join("public_pool.txt"), out).map_err(|e| e.to_string())?;
    Ok(lines.len())
}

/// Cards that would improve `deck` and could come in packs handed out from session
/// `next_session` on, best first.
pub fn upgrades(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    next_session: u32,
) -> Vec<Upgrade> {
    let Some(judge) = Judge::new(deck, db, rules) else {
        return Vec::new();
    };
    // For each set still to be opened: your packs, each other player's packs, and the
    // first session its cards could be in a deck.
    let roster = &rules.roster;
    let mut sets: Vec<(String, u32, Vec<u32>, u32)> = Vec::new();
    for player in std::iter::once(&roster.me).chain(&roster.others) {
        for d in season_packs(db, player) {
            if d.session < next_session || d.set.is_empty() || sets.iter().any(|s| s.0 == d.set) {
                continue;
            }
            let mine = packs_to_come(db, &roster.me, &d.set, next_session);
            let others: Vec<u32> = roster
                .others
                .iter()
                .map(|o| packs_to_come(db, o, &d.set, next_session))
                .collect();
            sets.push((d.set.clone(), mine, others, d.usable_from()));
        }
    }
    let mut out = Vec::new();
    for card in db.cards.iter().filter(|c| !c.is_land() && judge.fits(c, coll)) {
        let Some((set, mine, others, usable_from)) = sets.iter().find(|s| s.0 == card.set) else {
            continue;
        };
        let Some(p) = judge.pick(card, Origin::Pack, 0, &Tested::new()) else {
            continue;
        };
        if p.gain < MIN_GAIN {
            continue;
        }
        let odds = chance_per_pack(card, db);
        let (you, table, league) = spread_odds(odds, *mine, others, TABLE_PLAYERS as usize);
        out.push(Upgrade {
            card: card.clone(),
            gain: p.gain,
            replaces: p.cut,
            reasons: p.reasons,
            set_name: crate::packs::set_name(set),
            packs: *mine,
            usable_from: *usable_from,
            you,
            table,
            league,
        });
    }
    out.sort_by(|a, b| b.gain.total_cmp(&a.gain));
    out
}

/// One line describing how an upgrade could come.
pub fn describe(u: &Upgrade) -> String {
    format!(
        "{} ({}, usable from Session {}): you open it {:.0}% · your table {:.0}% · anyone in the league {:.0}%",
        u.set_name,
        if u.packs == 0 {
            "not in your packs - draft it from a table-mate".to_string()
        } else {
            format!("{} of your packs", u.packs)
        },
        u.usable_from,
        u.you * 100.0,
        u.table * 100.0,
        u.league * 100.0
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn finds_pack_upgrades() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let db = CardDb::load(&dir.join("cards.json")).unwrap();
        let mut counts = BTreeMap::new();
        for c in db
            .cards
            .iter()
            .filter(|c| c.set == "MSH" && c.identity().count() <= 1)
            .take(150)
        {
            counts.insert(c.name.clone(), 1);
        }
        let cmd = db
            .cards
            .iter()
            .find(|c| c.can_be_commander() && c.identity().count() == 2 && c.set == "MSH")
            .unwrap();
        counts.insert(cmd.name.clone(), 1);
        let coll = Collection::new(dir.join("none.txt"), counts);
        let rules = Rules::default();
        let (deck, _) = crate::analysis::autobuild(cmd, &db, &coll, &rules, None, None);
        let ups = upgrades(&deck, &db, &coll, &rules, 2);
        assert!(!ups.is_empty());
        for u in &ups {
            assert!(u.you <= u.table && u.table <= u.league && u.league <= 1.0);
            assert!(u.gain >= MIN_GAIN);
        }
    }
}

#[cfg(test)]
mod unavailable_tests {
    use super::*;

    #[test]
    fn marked_cards_leave_the_public_pool() {
        let dir = std::env::temp_dir().join(format!("msh_unavail_{}", std::process::id()));
        let _ = crate::vfs::create_dir_all(&dir);
        crate::vfs::write(dir.join("public_pool.txt"), "1 Propaganda\n1 Opt\n").unwrap();
        mark_unavailable(&dir, "Propaganda").unwrap();
        mark_unavailable(&dir, "propaganda").unwrap(); // no duplicate
        assert_eq!(unavailable(&dir), ["Propaganda"]);
        let pool = load_public_pool(&dir);
        assert!(pool.counts.contains_key("Opt"));
        assert!(!pool.counts.contains_key("Propaganda"));
        assert_eq!(pool.owned("Propaganda"), 0);
        mark_available(&dir, "PROPAGANDA").unwrap();
        assert!(unavailable(&dir).is_empty());
        assert!(load_public_pool(&dir).counts.contains_key("Propaganda"));
        let _ = crate::vfs::remove_dir_all(&dir);
    }
}
