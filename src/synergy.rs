//! How the open deck's cards work together, read from their rules text: which cards reward
//! something and which feed it, which rewards go hungry, which board wipes hit the deck's own
//! creatures, and the themes it is a few cards short of. Everything here is a reading, not a
//! measurement, so it never carries a win rate; measured groups are in `theme_packs`.

use crate::analysis::{self, resolved};
use crate::archetypes::{self, ARCHETYPES};
use crate::card::Card;
use crate::db::{CardDb, Collection, Rules};
use crate::deck::Deck;
use std::collections::BTreeSet;

/// Cards of the deck around one thing: those that reward it and those that supply it.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// "Equipment", "Villains".
    pub about: String,
    pub rewards: Vec<String>,
    /// The commander is one of `rewards`: always there, so it counts most.
    pub commander: bool,
    /// A card that rewards it also supplies it (Smaug makes his own Treasure).
    pub self_fed: bool,
    pub feeds: Vec<String>,
    /// How many feeders the deck wants for the rewards to work reliably.
    pub wanted: u32,
    /// The rewards do little without feeders.
    pub needs: bool,
}

impl Group {
    /// Enough of a link to show.
    pub fn links(&self) -> bool {
        self.feeds.len() >= if self.commander { 1 } else { LINKS }
    }
}

/// What the card wants when its own reward is read off its text as clearly as a trigger.
const CLEAR: f32 = 0.75;
/// How well a card must feed a mechanic to be named.
const FEEDS: f32 = 0.5;

/// Readings about what nearly every deck has: a link through them says nothing.
const COMMON: [&str; 3] = ["card draw", "mana sources", "enters-effect creatures"];

/// Readings where the text of a card that supplies the thing also reads as wanting it (every
/// Equipment says "equipped creature", every amass card "amass"): such a card needs no other.
const SELF: [&str; 5] =
    ["Equipment", "Vehicles", "amass cards", "Jace/planeswalker cards", "land fetchers"];

/// Supply that a group without the commander needs to be shown: two or three particular cards
/// seldom meet in a big singleton deck.
const LINKS: usize = 3;

/// Does `c` clearly reward `need`?
fn rewards(need: &str, c: &Card) -> bool {
    analysis::mechanic_deck_payoff(need, c).is_some_and(|p| p >= CLEAR)
        && !(SELF.contains(&need) && feeds(need, c))
        // Opponents' creatures dying asks nothing of your own.
        && !(need.starts_with("sacrifice")
            && c.text_lower().contains("creature an opponent controls dies"))
        && match need {
            // A creature that likes to attack is no partner for other attackers: only cards
            // that reward the others' attacks are.
            "evasive/haste creatures" => OTHERS_ATTACK.iter().any(|w| c.text_lower().contains(w)),
            // Yours, not a creature to destroy.
            "big creatures" => {
                let t = c.text_lower();
                t.contains("you control a creature with power 4")
                    || t.contains("creature you control with power 4")
                    || t.contains("greatest power among")
            }
            _ => true,
        }
        // Doctor Doom's own Doombots are the artifact creatures he asks for.
        && !(need == "Plans" && c.text_lower().contains("artifact creature or a plan"))
}

const OTHERS_ATTACK: [&str; 7] = [
    "whenever a creature you control attacks",
    "whenever a creature you control deals combat damage",
    "whenever one or more creatures you control",
    "whenever you attack",
    "additional combat phase",
    "raid —",
    "if you attacked this turn",
];

fn feeds(need: &str, c: &Card) -> bool {
    if need == "big creatures" {
        // (The builder also counts five-drops, whatever their size.)
        return c.is_creature()
            && c.power.as_deref().and_then(|p| p.parse::<i32>().ok()).is_some_and(|p| p >= 4);
    }
    analysis::mechanic_feed(need, c).is_some_and(|f| f >= FEEDS)
}

/// Does `c` care about creature type `low`? Its own name doesn't count (Massacre Wurm).
fn wants_type(c: &Card, low: &str) -> bool {
    let name = c.name.to_lowercase();
    let short = name.split(',').next().unwrap_or(&name);
    let t = c.text_lower().replace(name.as_str(), "~").replace(short, "~");
    analysis::cares_about_type(&t, low)
}

/// A reading's `need` as a heading.
fn heading(need: &str) -> &str {
    match need {
        "other noncreature spells" => "noncreature spells besides instants and sorceries",
        "creature tokens for anthems" => "creature tokens",
        "legendaries/artifacts/Sagas" => "legends, artifacts and Sagas",
        "sacrifice outlets / fodder" => "creatures dying, and ways to sacrifice them",
        "evasive/haste creatures" => "creatures with evasion or haste",
        "Jace/planeswalker cards" => "planeswalkers",
        "scry/surveil cards" => "scry and surveil",
        "graveyard fillers" => "cards in your graveyard",
        "land fetchers" => "extra lands",
        n => n,
    }
}

/// The deck's groups with at least one reward, the commander's first, then the best fed.
pub fn groups(deck: &Deck, db: &CardDb, rules: &Rules) -> Vec<Group> {
    let scale = rules.deck_size as f32 / 60.0;
    let lead: Vec<&Card> = deck.commanders().into_iter().filter_map(|n| db.get(n)).collect();
    let spells: Vec<&Card> =
        resolved(deck, db).into_iter().map(|(c, _)| c).filter(|c| !c.is_land()).collect();
    let mut out = Vec::new();
    let mut add = |about: String, wanted: f32, needs: bool, pay: &dyn Fn(&Card) -> bool, feed: &dyn Fn(&Card) -> bool| {
        let led: Vec<String> = lead.iter().filter(|c| pay(c)).map(|c| c.name.clone()).collect();
        let commander = !led.is_empty();
        // A card with another mode to choose isn't stuck without them.
        let needs = needs
            && lead.iter().chain(&spells).any(|c| pay(c) && !c.text_lower().contains("choose one"));
        let self_fed = lead.iter().chain(&spells).any(|c| pay(c) && feed(c));
        let rewards: Vec<String> = led
            .into_iter()
            .chain(spells.iter().filter(|c| pay(c)).map(|c| c.name.clone()))
            .collect();
        if rewards.is_empty() {
            return;
        }
        // (A card that only rewards itself is no link.)
        let feeds: Vec<String> = spells
            .iter()
            .filter(|c| feed(c) && rewards.iter().any(|r| *r != c.name))
            .map(|c| c.name.clone())
            .collect();
        out.push(Group {
            about,
            rewards,
            commander,
            self_fed,
            feeds,
            wanted: (wanted * scale).round() as u32,
            needs,
        });
    };
    for need in analysis::mechanic_needs().filter(|n| !COMMON.contains(n)) {
        let (wanted, gates) = analysis::mechanic_wants(need).unwrap_or((6.0, false));
        add(
            heading(need).to_string(),
            wanted,
            gates,
            &|c| rewards(need, c),
            &|c| feeds(need, c),
        );
    }
    // Creature types the deck's cards care about, the deck's own or not.
    let types: BTreeSet<String> = db
        .cards
        .iter()
        .filter(|c| c.is_creature())
        .flat_map(|c| c.subtypes())
        .filter(|t| t.len() >= 3)
        .collect();
    for t in &types {
        let low = t.to_lowercase();
        let many = archetypes::plural(&low);
        if !spells.iter().chain(&lead).any(|c| {
            c.text_lower().contains(&low) || c.text_lower().contains(&many)
        }) {
            continue;
        }
        add(
            archetypes::plural(t),
            12.0,
            true,
            &|c| wants_type(c, &low),
            &|c| c.is_creature() && c.subtypes().iter().any(|s| s.eq_ignore_ascii_case(t)),
        );
    }
    out.sort_by(|a, b| {
        (b.commander, b.feeds.len().min(1), b.rewards.len() * b.feeds.len())
            .cmp(&(a.commander, a.feeds.len().min(1), a.rewards.len() * a.feeds.len()))
            .then_with(|| a.about.cmp(&b.about))
    });
    out
}

/// Rewards that do little without feeders and get none; for the commander, under a third of
/// what it wants. (The readings are too loose to call a deck with a few feeders short.)
pub fn hungry(groups: &[Group]) -> Vec<&Group> {
    groups
        .iter()
        .filter(|g| g.needs && !g.self_fed)
        .filter(|g| {
            let n = g.feeds.len();
            n == 0 || g.commander && 3 * n < g.wanted as usize
        })
        .collect()
}

/// A board wipe of the deck and how many of the deck's own creatures it would kill.
#[derive(Debug, Clone, PartialEq)]
pub struct Wipe {
    pub card: String,
    /// The ways it can be played: ("odd", 9), or one without a name.
    pub ways: Vec<(String, u32)>,
    /// The deck's creatures, the commander and the wipe itself left out.
    pub creatures: u32,
}

impl Wipe {
    /// Own creatures lost played the kindest way.
    pub fn least(&self) -> u32 {
        self.ways.iter().map(|w| w.1).min().unwrap_or(0)
    }
}

/// The deck's wipes that can kill its own creatures, the commander's too. Wipes whose words
/// this doesn't read are left out rather than guessed at.
pub fn wipes(deck: &Deck, db: &CardDb) -> Vec<Wipe> {
    let cards = resolved(deck, db);
    let lead: Vec<&Card> = deck.commanders().into_iter().filter_map(|n| db.get(n)).collect();
    let mut out: Vec<Wipe> = lead
        .iter()
        .copied()
        .chain(cards.iter().map(|(c, _)| *c))
        .filter_map(|w| {
            let own: Vec<(&Card, u32)> = cards
                .iter()
                .copied()
                .filter(|(c, _)| c.is_creature() && c.name != w.name)
                .filter(|(c, _)| !lead.iter().any(|l| l.name == c.name))
                .collect();
            let ways: Vec<(String, u32)> = kills(w)
                .into_iter()
                .map(|(name, dies)| {
                    (name, own.iter().filter(|(c, _)| dies.hits(c)).map(|(_, n)| n).sum())
                })
                .collect();
            let creatures = own.iter().map(|(_, n)| n).sum();
            (ways.iter().any(|x| x.1 > 0)).then(|| Wipe { card: w.name.clone(), ways, creatures })
        })
        .collect();
    out.sort_by(|a, b| b.least().cmp(&a.least()).then_with(|| a.card.cmp(&b.card)));
    out
}

/// Which creatures one clause of a wipe kills.
#[derive(Debug, Clone, PartialEq)]
enum Dies {
    All,
    Parity(u32),
    AtMost(u32),
    AtLeast(u32),
    /// Damage, or -N/-N.
    Toughness(i32),
    /// Damage to creatures not of this type.
    Unless(i32, String),
    /// Damage to creatures without flying.
    Ground(i32),
}

impl Dies {
    fn hits(&self, c: &Card) -> bool {
        match self {
            Dies::All => true,
            Dies::Parity(p) => c.mana_value() % 2 == *p,
            Dies::AtMost(n) => c.mana_value() <= *n,
            Dies::AtLeast(n) => c.mana_value() >= *n,
            // (An unknown toughness, "*", isn't counted.)
            Dies::Toughness(n) => {
                c.toughness.as_deref().and_then(|t| t.parse::<i32>().ok()).is_some_and(|t| t <= *n)
            }
            Dies::Unless(n, kind) => {
                Dies::Toughness(*n).hits(c)
                    && !c.subtypes().iter().any(|s| s.eq_ignore_ascii_case(kind))
            }
            Dies::Ground(n) => Dies::Toughness(*n).hits(c) && !c.parsed().has_keyword("flying"),
        }
    }
}

/// The ways to play a wipe that hits every player's creatures: (name, what dies).
fn kills(w: &Card) -> Vec<(String, Dies)> {
    let mut out = Vec::new();
    let number = |s: &str| {
        s.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok()
    };
    for clause in w.text_lower().split(['\n', '.']) {
        let c = clause.trim().trim_start_matches(['•', ' ']);
        let mass = ["destroy all creatures", "exile all creatures", "destroy each other creature", "destroy each creature"]
            .iter()
            .find_map(|m| c.split_once(m).map(|(_, rest)| rest));
        if let Some(rest) = mass {
            if let Some(n) = rest.strip_prefix(" with mana value ") {
                if n.contains("chosen quality") {
                    out.push(("odd".into(), Dies::Parity(1)));
                    out.push(("even".into(), Dies::Parity(0)));
                } else if let (Some(k), true) = (number(n), n.ends_with("or less")) {
                    out.push((format!("mana value {k} or less"), Dies::AtMost(k)));
                } else if let (Some(k), true) = (number(n), n.ends_with("or greater")) {
                    out.push((format!("mana value {k} or more"), Dies::AtLeast(k)));
                }
            } else if rest.is_empty() {
                out.push((String::new(), Dies::All));
            }
        } else if let Some((before, to)) = c.split_once(" damage to each ") {
            let Some(k) = before.rsplit(' ').next().and_then(|n| n.parse().ok()) else {
                continue;
            };
            let to = to.strip_suffix(" and each opponent").unwrap_or(to);
            let kind = to.strip_prefix("non-").and_then(|t| t.strip_suffix(" creature"));
            match (to, kind) {
                ("creature", _) => out.push((String::new(), Dies::Toughness(k))),
                ("creature without flying", _) => out.push((String::new(), Dies::Ground(k))),
                (_, Some(kind)) => out.push((String::new(), Dies::Unless(k, kind.into()))),
                _ => {}
            }
        } else if let Some((_, n)) = c.split_once("all creatures get -") {
            let by = n.split_once("/-").and_then(|(_, t)| number(t));
            if let Some(k) = by {
                out.push((String::new(), Dies::Toughness(k as i32)));
            }
        }
    }
    out
}

/// A theme the deck is close to: `ARCHETYPES[index]`.
#[derive(Debug, Clone)]
pub struct Near {
    pub index: usize,
    /// Fitting cards in the deck, and how many the theme wants.
    pub have: u32,
    pub wanted: u32,
    /// Cards the player owns that fit and aren't in the deck, best fit first.
    pub owned: Vec<String>,
}

/// How many cards short still counts as "a few".
pub const FEW: u32 = 5;

/// The themes (creature types and set traits, and plans built on one mechanic) that the deck
/// rewards and has most of the cards for, but not all: nearest first.
pub fn near(deck: &Deck, db: &CardDb, coll: &Collection, rules: &Rules) -> Vec<Near> {
    let wanted = (archetypes::ENABLERS_WANTED * rules.deck_size as f32 / 60.0).round() as u32;
    let Some(id) = deck.identity(db) else {
        return Vec::new();
    };
    let lead: Vec<&Card> = deck.commanders().into_iter().filter_map(|n| db.get(n)).collect();
    let spells: Vec<&Card> = resolved(deck, db).into_iter().map(|(c, _)| c).collect();
    let mut out: Vec<Near> = ARCHETYPES
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.sparse)
        .filter_map(|(index, a)| {
            // What the theme is named for: its other themes (big creatures for Wolves) would
            // find it in decks that have nothing to do with it.
            let main = a.themes.first().filter(|t| !COMMON.contains(&t.label().as_str()))?;
            if !a.color_set().is_subset_of(id) {
                return None;
            }
            let fits = |c: &Card| !c.is_land() && a.in_colors(c) && main.read(c).1 >= FEEDS;
            let have = spells.iter().filter(|c| fits(c)).count() as u32;
            // Somebody has to reward the theme, or its cards are only similar.
            let led = lead.iter().any(|c| main.read(c).0 >= CLEAR);
            let paid = spells.iter().filter(|c| main.read(c).0 >= CLEAR).count();
            if !led && paid < 2 || have >= wanted || wanted - have > FEW {
                return None;
            }
            let mut owned: Vec<(f32, &Card)> = db
                .cards
                .iter()
                .filter(|c| fits(c) && c.identity().is_subset_of(id))
                .filter(|c| deck.used(&c.name) == 0 && analysis::available(c, deck, coll, rules) > 0)
                .map(|c| (a.fit(c).score(), c))
                .collect();
            owned.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.name.cmp(&y.1.name)));
            let owned = owned.into_iter().map(|(_, c)| c.name.clone()).collect();
            Some(Near { index, have, wanted, owned })
        })
        .collect();
    out.sort_by_key(|n| n.wanted - n.have);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (CardDb, Collection, Rules) {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let coll = Collection::load(&dir.join("collection.txt")).unwrap();
        let rules = Rules { deck_size: 75, singleton: true, ..Default::default() };
        (CardDb::load(&dir.join("cards.json")).unwrap(), coll, rules)
    }

    fn deck(file: &str, db: &CardDb) -> Deck {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("league_data/decks");
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        Deck::from_text(file, &text, db)
    }

    #[test]
    fn groups_link_rewards_to_what_feeds_them() {
        let (db, _, rules) = setup();
        let g = groups(&deck("Thomas.txt", &db), &db, &rules);
        let dwarves = g.iter().find(|g| g.about == "Dwarves").unwrap();
        assert!(dwarves.links() && !dwarves.commander);
        assert!(dwarves.rewards.contains(&"Balin, Loremaster".to_string()));
        assert!(dwarves.feeds.contains(&"Bofur, Reliable Guardian".to_string()));
        assert_eq!(dwarves.wanted, 15);
        // Thorin is storied: what the commander rewards comes first.
        assert!(g[0].commander && g[0].about == "legends, artifacts and Sagas");
        // An Equipment supplies Equipment; its "equipped creature" doesn't ask for more.
        let gear = g.iter().find(|g| g.about == "Equipment").unwrap();
        assert!(gear.feeds.contains(&"Ragged Short Spear".to_string()));
        assert!(!gear.rewards.contains(&"Ragged Short Spear".to_string()));
    }

    #[test]
    fn warnings_leave_out_cards_that_help_themselves() {
        let (db, _, rules) = setup();
        let hungry_in = |d: &Deck| -> Vec<String> {
            hungry(&groups(d, &db, &rules)).iter().map(|g| g.about.clone()).collect()
        };
        // Massacre Wurm's name, Doctor Doom's Doombots, Quinjet's own crew text.
        let thanos = deck("Brom - Thanos 75-card singleton (Dec 24).txt", &db);
        assert_eq!(hungry_in(&thanos), Vec::<String>::new());
        // Smaug makes his own Treasure; The Notary Hobbits make their own Halflings.
        assert_eq!(hungry_in(&deck("Will.txt", &db)), Vec::<String>::new());
        assert!(!hungry_in(&deck("John.txt", &db)).contains(&"Halflings".to_string()));
        // Compel Brutality has a mode that needs no planeswalker.
        assert!(!hungry_in(&deck("John.txt", &db)).contains(&"planeswalkers".to_string()));
        // Nothing in Thanos's deck is an Elf: a lone lord is left waiting.
        let mut d = thanos.clone();
        d.add("Down in the Valley", 1);
        assert_eq!(hungry_in(&d), vec!["Elves".to_string()]);
    }

    /// Readings the reviewer found wrong on real decks.
    #[test]
    fn rewards_are_for_other_cards() {
        let (db, _, _) = setup();
        let card = |n: &str| db.get(n).unwrap();
        let attack = "evasive/haste creatures";
        for own in ["Ravening Warg", "Viv Vision, Teen Synthezoid", "Afterthought Sentry", "Trygon Predator", "Dragon Mage"] {
            assert!(!rewards(attack, card(own)), "{own}");
        }
        assert!(rewards(attack, card("Ingris Stingerquill")));
        assert!(rewards(attack, card("Aurelia, the Warleader")));
        assert!(!feeds("big creatures", card("Cloudblazer")));
        assert!(feeds("big creatures", card("Zetalpa, Primal Dawn")));
        assert!(!rewards("big creatures", card("Stone by Sunlight")));
        assert!(!rewards("big creatures", card("Murdock's Crusade")));
        assert!(rewards("big creatures", card("Ravening Warg")));
        assert!(rewards("big creatures", card("Prime Speaker Zegana")));
    }

    #[test]
    fn wipes_count_the_decks_own_creatures() {
        let (db, _, _) = setup();
        let d = deck("Brom - Thanos 75-card singleton (Dec 24).txt", &db);
        let own: Vec<&Card> =
            resolved(&d, &db).into_iter().map(|(c, _)| c).filter(|c| c.is_creature()).collect();
        let n = own.len() as u32;
        let odd = own.iter().filter(|c| c.mana_value() % 2 == 1).count() as u32;
        let w = wipes(&d, &db);
        let of = |card: &str| w.iter().find(|w| w.card == card).unwrap();
        assert_eq!(of("Fumigate").ways, vec![(String::new(), n)]);
        let thanos = of("Thanos, the Mad Titan");
        assert_eq!(thanos.ways, vec![("odd".into(), odd), ("even".into(), n - odd)]);
        assert_eq!(thanos.least(), odd.min(n - odd));
        // Two damage to each non-Villain creature spares the Villains and the tough.
        let siege = of("Avengers: Under Siege").ways[0].1;
        assert!(siege > 0 && siege < n);
        // One-sided: only opponents' creatures get -2/-2.
        assert!(!w.iter().any(|w| w.card == "Massacre Wurm"));
    }

    #[test]
    fn wipe_texts_are_read() {
        let (db, _, _) = setup();
        let k = |n: &str| kills(db.get(n).unwrap()).into_iter().map(|(_, d)| d).collect::<Vec<_>>();
        assert_eq!(k("Austere Command"), vec![Dies::AtMost(3), Dies::AtLeast(4)]);
        assert_eq!(k("Blasphemous Act"), vec![Dies::Toughness(13)]);
        assert_eq!(k("Desolation of Smaug"), vec![Dies::Unless(3, "dragon".into())]);
        assert_eq!(k("Seismic Rupture"), vec![Dies::Ground(2)]);
        assert_eq!(k("Rise of the Deathbringer"), vec![Dies::Toughness(3)]);
        for one_sided in ["Glóin the Mighty", "Fulminous Forte", "Impact Tremors", "Boltwave"] {
            assert_eq!(k(one_sided), vec![], "{one_sided}");
        }
    }

    #[test]
    fn near_themes_are_really_played() {
        let (db, coll, rules) = setup();
        let of = |file: &str| -> Vec<(&str, u32)> {
            near(&deck(file, &db), &db, &coll, &rules)
                .iter()
                .map(|n| (ARCHETYPES[n.index].name, n.have))
                .collect()
        };
        assert!(of("Thomas.txt").iter().any(|n| n.0 == "Dwarves"));
        assert!(!of("Thomas.txt").iter().any(|n| n.0 == "Midrange value"));
        // Thanos has big creatures but no Wolf or Dinosaur theme.
        let thanos = "Brom - Thanos 75-card singleton (Dec 24).txt";
        assert!(!of(thanos).iter().any(|n| ["Wolves", "Dinosaurs"].contains(&n.0)));
        let d = deck(thanos, &db);
        for n in near(&d, &db, &coll, &rules) {
            assert!(n.have < n.wanted && n.wanted - n.have <= FEW);
            for c in &n.owned {
                assert!(coll.owned(c) > 0 && d.used(c) == 0, "{c}");
            }
        }
    }
}
