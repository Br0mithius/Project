//! What job a card does in the deck, for decks where every card must pull its weight (the
//! lock-out control plan: answers, locks, card advantage, ramp, and creatures that matter).
//!
//! A card with no job is filler: it may still win simulated games against a weak table, but
//! it doesn't add to the plan. Creatures are welcome when they have a use - evasion,
//! deathtouch or lifelink (they stop attacks), an effect that answers, draws, ramps or locks,
//! or a drain. Vanilla stats, reach, prowess and one-shot Treasure/Food don't count, and a
//! single "exile the top card, you may play it" isn't card advantage.

use crate::card::Card;
use crate::db::Collection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Job {
    /// Exile-until-it-leaves, counterspells, "can't attack/block", tappers, taxes.
    Lock,
    /// Targeted removal (spells or creatures that deal with a threat).
    Removal,
    /// Board wipes and one-sided shrinks.
    Sweeper,
    /// Two or more cards, or repeatable draw.
    CardAdvantage,
    /// Repeatable mana or land search.
    Ramp,
    /// Flying: a threat that gets through, and a blocker against flyers.
    Evasion,
    /// Deathtouch or lifelink: opponents don't want to attack into it.
    Deterrent,
    /// Each opponent loses life / takes damage: a way to close.
    Drain,
    /// Several real bodies from one card (tokens with 3+ power or flying).
    Board,
}

impl Job {
    pub fn label(self) -> &'static str {
        match self {
            Job::Lock => "lock",
            Job::Removal => "removal",
            Job::Sweeper => "sweeper",
            Job::CardAdvantage => "card advantage",
            Job::Ramp => "ramp",
            Job::Evasion => "flying",
            Job::Deterrent => "deathtouch/lifelink",
            Job::Drain => "drain",
            Job::Board => "bodies",
        }
    }
}

fn has_kw(card: &Card, kw: &str) -> bool {
    card.parsed().has_keyword(kw)
        || card
            .oracle_text
            .lines()
            .next()
            .is_some_and(|l| l.to_lowercase().split(", ").any(|k| k.trim() == kw))
}

/// The jobs `card` does (empty for lands and for filler).
pub fn jobs(card: &Card) -> Vec<Job> {
    let mut out = Vec::new();
    if card.is_land() {
        return out;
    }
    // Reminder text (in parentheses) explains keywords - a Treasure's "{T}, Sacrifice: add
    // one mana" isn't repeatable ramp - so it's left out.
    let mut t = String::new();
    let mut depth = 0;
    for ch in card.oracle_text.to_lowercase().chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            c if depth == 0 => t.push(c),
            _ => {}
        }
    }
    let has = |s: &str| t.contains(s);
    let creature = card.is_creature();
    // Locks and answers that hold a permanent.
    let exiles = has("exile target") || has("exile up to one target");
    if (exiles && (has("leaves the battlefield") || has("until ~ leaves")))
        || has("counter target")
        || has("can't attack")
        || has("can't block")
        || has("doesn't untap")
        || has("don't untap")
        || has("tap target")
        || (has("cost") && has("more to cast"))
        || has("more for each")
        || has("can't cast")
    {
        out.push(Job::Lock);
    }
    let roles = card.roles();
    if roles.contains(&crate::card::Role::Sweeper)
        || has("destroy all")
        || has("creatures your opponents control get -")
        || ((has("destroy each") || has("exile each")) && has("creature"))
        || (has("each creature") && (has("gets -") || has("damage")))
        || (has("damage to each") && has("creature"))
    {
        out.push(Job::Sweeper);
    }
    if roles.contains(&crate::card::Role::Removal)
        || has("destroy target")
        || (has("exile target") && !has("from your graveyard") && !has("card from"))
        || (has("deals")
            && (has("to any target") || has("any other target") || has("target creature")))
        || (has("deals damage equal") && has("noncreature spell"))
    {
        if !out.contains(&Job::Lock) || has("destroy target") {
            out.push(Job::Removal);
        }
    }
    // Card advantage: two or more cards, or a repeatable draw.
    let repeatable = has("whenever") || has("at the beginning") || has("{t}:") || has(": draw");
    if has("draw two")
        || has("draws two")
        || has("draw three")
        || has("draw x")
        || has("draw cards equal")
        || has("draws cards equal")
        || has("connive")
        // Looting ("discard a card: draw a card", Óin the Brave) trades one card for one:
        // card filtering, not card advantage.
        || (has("draw a card") && repeatable && !has("discard a card"))
        || (has("draw a card") && has("each opponent discards"))
    {
        out.push(Job::CardAdvantage);
    }
    // Repeatable mana (not restricted to artifacts) or land search.
    let taps_for_mana = t.lines().any(|l| {
        (l.contains("{t}") || l.contains("{t},"))
            && (l.contains("add {") || l.contains("add one mana") || l.contains("add x mana"))
            && !l.contains("can't be spent")
    });
    // Landcycling isn't ramp: the card is a land in all but name and counts toward the land
    // cap (see `mana`).
    // Land search of any wording ("for up to two basic land cards", "for a land card").
    let finds_land = t.lines().any(|l| {
        l.contains("search your library for")
            && l.contains("land")
            && !l.contains("landcycling")
            && !l.contains("cycling")
    });
    if taps_for_mana || finds_land || has("play an additional land") {
        out.push(Job::Ramp);
    }
    if creature {
        if has_kw(card, "flying") {
            out.push(Job::Evasion);
        }
        if has_kw(card, "deathtouch") || has_kw(card, "lifelink") {
            out.push(Job::Deterrent);
        }
    }
    if has("each opponent loses") || has("damage to each opponent") || has("each opponent discards")
    {
        out.push(Job::Drain);
    }
    // A token every turn or on a trigger that keeps happening is a board that rebuilds
    // itself (Alien Invasion: a hasty token each combat, one counter bigger each time -
    // measured +4.6 win-rate points in the lock-out deck, where it was being left out as
    // filler).
    let token_engine = t.lines().any(|l| {
        l.contains("create")
            && l.contains("creature token")
            && (l.starts_with("at the beginning of") || l.starts_with("whenever"))
    });
    if has("create two")
        || (has("create") && has("creature token") && has("flying"))
        || token_engine
    {
        out.push(Job::Board);
    }
    out.sort();
    out.dedup();
    out
}

/// A card's main role in the deck, for grouping and colour-coding: the first of its jobs in
/// the order a control deck cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Lock,
    Answer,
    Cards,
    Ramp,
    Threat,
    Filler,
    Land,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Lock,
        Category::Answer,
        Category::Cards,
        Category::Ramp,
        Category::Threat,
        Category::Filler,
        Category::Land,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Lock => "Locks",
            Category::Answer => "Answers",
            Category::Cards => "Card advantage",
            Category::Ramp => "Ramp",
            Category::Threat => "Threats",
            Category::Filler => "Filler",
            Category::Land => "Lands",
        }
    }
}

/// `card`'s main role (see `Category`).
pub fn category(card: &Card) -> Category {
    if card.is_land() {
        return Category::Land;
    }
    let j = jobs(card);
    if j.contains(&Job::Lock) {
        Category::Lock
    } else if j.contains(&Job::Removal) || j.contains(&Job::Sweeper) {
        Category::Answer
    } else if j.contains(&Job::CardAdvantage) {
        Category::Cards
    } else if j.contains(&Job::Ramp) {
        Category::Ramp
    } else if j.is_empty() {
        Category::Filler
    } else {
        Category::Threat
    }
}

/// What a lock-out control deck must hold: at least this many cards (of 60) doing one of
/// these jobs. Auto-build fills them first, and the swap search never trades below them.
pub const QUOTAS: [(u32, &[Job]); 4] = [
    (5, &[Job::Lock]),
    (9, &[Job::Removal, Job::Sweeper]),
    (7, &[Job::CardAdvantage]),
    (8, &[Job::Ramp]),
];

/// The plan's groups with the minimums the lab and optimiser hold a deck to when they
/// swap single cards (`swap_keeps_plan`, `keeps_plan`): a lock goes out only for a lock
/// unless the deck has locks to spare. The same minimums auto-build fills (1 Dec: the old
/// 9 answers / 7 card advantage / 8 ramp left the optimiser no cross-kind swap in Thanos's
/// deck, so its 5-minute refine never changed the auto-build).
pub fn quotas() -> [(u32, &'static [Job]); 4] {
    build_quotas()
}

/// The minimums auto-build fills before anything else: 5 locks and 8 ramp, nothing else.
/// Playtests set this (examples/quota_lab.rs: the lock-out deck built under many settings,
/// played against the peer field and the real table, leaders confirmed on 12,000 fresh
/// games, three pools). Against the old 5 locks / 9 answers / 7 card advantage / 8 ramp
/// plus the archetype's creature, draw and ramp targets: +1.9 ± 0.3 on the user's pool,
/// +1.5 ± 0.2 on it with three Quinjets and no never-use list, +2.6 ± 0.2 from every
/// league card. No minimums at all lost 3.3 points from every card (no locks get in: they
/// score low one at a time), so the lock minimum is what keeps the plan a lock-out deck. A
/// quality floor on the slots measured worse (+0.7). Experiments can set counts
/// (`set_quota_counts`).
pub fn build_quotas() -> [(u32, &'static [Job]); 4] {
    use std::sync::atomic::Ordering;
    let mut q = QUOTAS;
    for (k, slot) in q.iter_mut().enumerate() {
        let v = QUOTA_COUNTS[k].load(Ordering::Relaxed);
        slot.0 = if v != u32::MAX {
            v
        } else if crate::analysis::variant_on(256) {
            // (Variant 256) no minimums: with measured card values driving the build,
            // Thanos's auto-build was identical with and without them (1 Dec).
            0
        } else {
            BUILD_MINIMUMS[k]
        };
    }
    q
}

/// Auto-build's minimums, in `QUOTAS` order (locks, answers, card advantage, ramp).
/// Ramp 4 (was 8, 1 Dec): 8 kept mana creatures such as Undercover Skrull (+0.1) in Thanos's
/// build over better cards (with the measured-job rule: benchmark +0.29 / +0.53 on two
/// seeds, both tested Thanos lists matched within 0.2).
pub const BUILD_MINIMUMS: [u32; 4] = [5, 0, 0, 4];

static QUOTA_COUNTS: [std::sync::atomic::AtomicU32; 4] = [
    std::sync::atomic::AtomicU32::new(u32::MAX),
    std::sync::atomic::AtomicU32::new(u32::MAX),
    std::sync::atomic::AtomicU32::new(u32::MAX),
    std::sync::atomic::AtomicU32::new(u32::MAX),
];
static QUOTA_FLOOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Playtest experiments: auto-build's minimum counts (locks, answers, card advantage,
/// ramp), and whether a slot takes only cards above the builder's quality floor. `None`
/// puts the shipped counts back.
pub fn set_quota_counts(counts: Option<[u32; 4]>, floor: bool) {
    use std::sync::atomic::Ordering;
    for k in 0..4 {
        QUOTA_COUNTS[k].store(counts.map_or(u32::MAX, |c| c[k]), Ordering::Relaxed);
    }
    QUOTA_FLOOR.store(floor, Ordering::Relaxed);
}

/// Whether the plan's slots take only cards above the builder's quality floor.
pub fn quota_floor() -> bool {
    QUOTA_FLOOR.load(std::sync::atomic::Ordering::Relaxed)
}

/// Does swapping `cut` for `add` keep `deck`'s plan? A card that fills one of the plan's
/// quotas (`QUOTAS`) is only swapped for a card doing that same job, unless the deck holds
/// `slack` more of them than the quota asks (room for that many swaps at once). So a lock
/// may be upgraded to a better lock, never traded for a body.
///
/// Why: playtests score a card by the opponents they are played against. Against weak
/// simulated decks nothing needs an answer and removal reads as dead weight (five removal
/// spells measured 4.6 win-rate points worse than five ordinary creatures against the
/// simulated league, about even against the real pod's decks, and 5.4 to 6.5 points
/// better against decks as strong as ours), so the measurements alone would strip a
/// control deck of the answers it needs when the opposition is real.
pub fn swap_keeps_plan(
    deck: &crate::deck::Deck,
    db: &crate::db::CardDb,
    cut: &str,
    add: &str,
    slack: u32,
) -> bool {
    swap_keeps_quotas(&quotas(), deck, db, cut, add, slack)
}

/// `swap_keeps_plan` against the given minimums.
pub fn swap_keeps_quotas(
    q: &[(u32, &'static [Job])],
    deck: &crate::deck::Deck,
    db: &crate::db::CardDb,
    cut: &str,
    add: &str,
    slack: u32,
) -> bool {
    let Some(cut_card) = db.get(cut) else {
        return true;
    };
    let cut_jobs = jobs(cut_card);
    let add_jobs = db.get(add).map(jobs).unwrap_or_default();
    q.iter().all(|(min, js)| {
        let in_group = |j: &[Job]| j.iter().any(|x| js.contains(x));
        if !in_group(&cut_jobs) || in_group(&add_jobs) {
            return true;
        }
        let have: u32 = deck
            .cards
            .iter()
            .filter(|(n, _)| db.get(n).is_some_and(|c| in_group(&jobs(c))))
            .map(|(_, k)| *k)
            .sum();
        have >= min + slack.max(1)
    })
}

/// Does `candidate` keep the plan `current` has? In each of the plan's groups (`QUOTAS`) it
/// holds at least the quota, or as many as `current` when that already has fewer. A
/// whole-deck alternative for a control deck must pass: otherwise a build with three fewer
/// locks could replace the deck in one step, past the like-for-like rule for single swaps.
pub fn keeps_plan(
    current: &crate::deck::Deck,
    candidate: &crate::deck::Deck,
    db: &crate::db::CardDb,
) -> bool {
    quotas().iter().all(|(min, js)| {
        let count = |d: &crate::deck::Deck| -> u32 {
            d.cards
                .iter()
                .filter(|(n, _)| {
                    db.get(n)
                        .is_some_and(|c| jobs(c).iter().any(|x| js.contains(x)))
                })
                .map(|(_, k)| *k)
                .sum()
        };
        count(candidate) >= (*min).min(count(current))
    })
}

/// Which of the plan's groups (`QUOTAS`) `card` counts in, one bit each.
pub fn plan_groups(card: &Card) -> u32 {
    let has = jobs(card);
    quotas()
        .iter()
        .enumerate()
        .filter(|(_, (_, js))| has.iter().any(|x| js.contains(x)))
        .fold(0, |bits, (k, _)| bits | 1 << k)
}

/// For each of the plan's groups: how many cards `deck` has in it, and the fewest another
/// version may have (`keeps_plan`).
pub fn plan_counts(deck: &crate::deck::Deck, db: &crate::db::CardDb) -> Vec<(u32, u32)> {
    let cards: Vec<(u32, u32)> = deck
        .cards
        .iter()
        .filter_map(|(n, k)| Some((plan_groups(db.get(n)?), *k)))
        .collect();
    quotas()
        .iter()
        .enumerate()
        .map(|(g, (min, _))| {
            let have = cards.iter().filter(|(b, _)| b & (1 << g) != 0).map(|(_, k)| k).sum();
            (have, (*min).min(have))
        })
        .collect()
}

/// True when `card` does no job (lands never count as filler).
pub fn is_filler(card: &Card) -> bool {
    !card.is_land() && jobs(card).is_empty()
}

/// Win-rate points above the deck's level (`SimValues::level`: the mean measured value of the
/// commander's decks), less one standard error, at which a measured card counts as doing a
/// job. Was 0.5 over the baseline itself (since 4 Dec); 0.23 keeps behaviour identical on the
/// 11 Dec shipped values, whose level was 0.27 (0.28 for Thanos). Relative since 12 Dec, so a campaign's zero point (its baseline cards) doesn't move cards
/// in or out of the pool. Variant 1024 puts the absolute 0.5 back.
pub const MEASURED_JOB_FLOOR: f32 = 0.23;
const MEASURED_JOB_FLOOR_ABS: f32 = 0.5;

/// Filler for a cohesive build: no job, and not measured clearly above the deck's level,
/// as measured for the deck's commander (`analysis::measured_power`), not pooled over every
/// deck. Pooled over the 22 campaign decks Rapid Rescue (+0.41 ± 0.08), She-Hulk, Jade
/// Defender and Dependable Quinjet fell under the floor and left Thanos's pool, though the
/// Thanos lists measure them +1.0 to +1.3 (11 Dec; builder gate on the owner's pool, gap to
/// the tested list: Session 5 -2.61 -> -1.20 ± 0.37, Session 6 -3.63 -> -0.15; benchmark
/// flat, only the Thanos and Storm builds change). Variant 4 puts the pooled value back.
pub fn is_filler_for(card: &Card, db: &crate::db::CardDb, commander: Option<&str>) -> bool {
    let p = if crate::analysis::variant_on(4) || commander.is_none() {
        db.sim_values.power(&card.name)
    } else {
        crate::analysis::measured_power(db, &card.name, commander)
    };
    let floor = if crate::analysis::variant_on(1024) {
        MEASURED_JOB_FLOOR_ABS
    } else {
        db.sim_values.level(commander) + MEASURED_JOB_FLOOR
    };
    // Variant 8192: the measured value itself must clear the floor, not the value less one
    // standard error (Artifist Acumen +0.55 ± 0.15 and Panther Pounce +0.57 ± 0.16 against
    // Thanos's 0.53 are kept in the pool then). Not adopted: 2 of 352 bench builds change
    // (seeds 693-700), Thanos's none (research/data/refine_shrink/RESULTS.md).
    let margin = if crate::analysis::variant_on(8192) { 0.0 } else { 1.0 };
    is_filler(card) && !p.is_some_and(|p| p.value - margin * p.se >= floor)
}

/// `coll` without filler: the pool a cohesive build may draw from (lands kept).
pub fn without_filler(
    coll: &Collection,
    db: &crate::db::CardDb,
    commander: Option<&str>,
) -> Collection {
    // Rebuilt with `Collection::new`, not by editing `counts`: ownership lookups go
    // through the collection's index, which must drop the filler too.
    // A card playtests measured clearly above a vanilla 3-drop is not filler, whatever job
    // the reading finds: Rage into the Valley (+1.6), She-Hulk, Jade Defender, Rapid Rescue
    // and Beorn's Hospitality were kept out of Thanos's build this way (1 Dec; was variant
    // 64: benchmark +0.08 / +0.36 alone, +0.29 / +0.53 with ramp minimum 4).
    coll.filtered(|name| {
        db.get(name)
            .is_none_or(|card| !is_filler_for(card, db, commander))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::CardDb;

    fn db() -> CardDb {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        CardDb::load(&dir.join("cards.json")).unwrap()
    }

    #[test]
    fn filler_judged_by_the_commanders_own_value() {
        // Explicit measurements, not the shipped file (which changes at every campaign):
        // the shape of 11 Dec - low in most decks, high and precise in the Thanos lists.
        use crate::playtest::simvalues::{Measurement, SimValues, SIM_VERSION};
        let mut db = db();
        let mm = |card: &str, deck: &str, value: f32, se: f32| Measurement {
            card: card.into(),
            deck: deck.into(),
            value,
            se,
            games: 1500,
            sim: SIM_VERSION,
            date: "2026-12-11".into(),
        };
        let rows = |thanos_shift: f32| {
            let decks = [
                ("Tatyova, Benthic Druid (league_Drake)", 0.2, 0.15),
                ("Ramos, Dragon Engine (league_Spencer)", 0.05, 0.06),
                ("Super-Skrull (league_Javi)", 0.4, 0.12),
                ("Kwia Vigorbloom (peer_Kwia_Vigorbloom)", -0.1, 0.2),
                ("Thanos, the Mad Titan (owner_Thanos)", 1.3, 0.3),
                (
                    "Thanos, the Mad Titan (peer_Thanos_the_Mad_Titan)",
                    1.1,
                    0.25,
                ),
            ];
            let mut out = Vec::new();
            for (d, v, se) in decks {
                let shift = if d.starts_with("Thanos") {
                    thanos_shift
                } else {
                    0.0
                };
                out.push(mm("Rapid Rescue", d, v + shift, se));
                // The rest of the deck sits at its zero point (the deck's level).
                for i in 0..20 {
                    out.push(mm(&format!("Other card {i}"), d, shift, 0.3));
                }
            }
            out
        };
        for shift in [0.0, -0.7, 0.6] {
            let mut v = SimValues::default();
            v.add(rows(shift));
            db.sim_values = v;
            let c = db.get("Rapid Rescue").unwrap().clone();
            assert!(is_filler(&c));
            // Pooled over every deck it sits under the floor; the Thanos lists measure it
            // well above, so it stays in Thanos's pool, wherever the Thanos campaign's zero
            // point lies.
            if shift == 0.0 {
                assert!(is_filler_for(&c, &db, None));
            }
            assert!(
                !is_filler_for(&c, &db, Some("Thanos, the Mad Titan")),
                "shift {shift}"
            );
        }
    }

    #[test]
    fn deck_level_is_the_commanders_mean() {
        use crate::playtest::simvalues::{Measurement, SimValues, SIM_VERSION};
        let m = |card: &str, deck: &str, value: f32| Measurement {
            card: card.into(),
            deck: deck.into(),
            value,
            se: 0.3,
            games: 1500,
            sim: SIM_VERSION,
            date: "2026-12-12".into(),
        };
        let mut v = SimValues::default();
        v.add(vec![
            m("A", "Thanos, the Mad Titan (x)", 1.0),
            m("B", "Thanos, the Mad Titan (x)", 0.0),
            m("A", "Super-Skrull (y)", -1.0),
            m("Command Tower", "Super-Skrull (y) [land vs basic]", 9.0),
        ]);
        assert!((v.level(Some("Thanos, the Mad Titan")) - 0.5).abs() < 1e-6);
        assert!((v.level(Some("Super-Skrull")) + 1.0).abs() < 1e-6);
        assert!((v.level(None) - 0.0).abs() < 1e-6, "lands left out");
        assert!(
            (v.level(Some("Nobody")) - 0.0).abs() < 1e-6,
            "falls back to every deck"
        );
    }

    #[test]
    fn filler_and_jobs_match_a_control_players_reading() {
        let db = db();
        let j = |n: &str| jobs(db.get(n).unwrap());
        // No real job: bodies, one-shot Treasure, one-shot impulse draw, reach.
        for n in [
            "Crimson Operative",
            "Ant-Man's Army",
            "Pet Avengers",
            "Hydraulic Helper",
        ] {
            assert!(j(n).is_empty(), "{} should be filler: {:?}", n, j(n));
        }
        // Creatures with a use.
        assert!(j("Vampire Nighthawk").contains(&Job::Evasion));
        assert!(j("Vampire Nighthawk").contains(&Job::Deterrent));
        assert!(j("Ravening Warg").contains(&Job::Deterrent));
        assert!(j("Cloudblazer").contains(&Job::CardAdvantage));
        assert!(j("Undercover Skrull").contains(&Job::Ramp));
        assert!(j("Doc Samson, Super Psychiatrist").contains(&Job::Ramp));
        assert!(j("Massacre Wurm").contains(&Job::Sweeper));
        assert!(j("Kang, Temporal Tyrant").contains(&Job::CardAdvantage));
        assert!(j("Arbiter of Woe").contains(&Job::Drain));
        // Locks and answers.
        for n in [
            "Web Up",
            "Stasis Snare",
            "Super Villain Lockup",
            "Sound the Trumpets",
        ] {
            assert!(j(n).contains(&Job::Lock), "{}: {:?}", n, j(n));
        }
        assert!(j("Fumigate").contains(&Job::Sweeper));
        assert!(j("Celebrate the Mountain-king").contains(&Job::Lock));
        assert!(!j("Political Triumph").contains(&Job::Sweeper));
        assert!(j("Hero's Downfall").contains(&Job::Removal));
        assert!(j("Futurist Forge").contains(&Job::CardAdvantage));
        assert!(j("Sol Ring").contains(&Job::Ramp));
        assert!(j("Alien Invasion").contains(&Job::Board));
        assert!(!j("Óin the Brave").contains(&Job::CardAdvantage));
        assert!(j("Essence Scatter").contains(&Job::Lock));
        assert!(j("Prime Speaker Zegana").contains(&Job::CardAdvantage));
        for n in ["Circuitous Route", "Springbloom Druid", "Burnished Hart"] {
            assert!(j(n).contains(&Job::Ramp), "{}: {:?}", n, j(n));
        }
        // The job-only pool really drops filler (ownership included).
        let coll = Collection::new(
            std::path::PathBuf::new(),
            [
                ("Crimson Operative".to_string(), 1),
                ("Sol Ring".to_string(), 1),
            ]
            .into(),
        );
        // The plan guard: a lock is swapped for a lock, not for a body, when the deck holds
        // no more locks than the plan asks.
        let mut deck = crate::deck::Deck::default();
        for n in [
            "Web Up",
            "Stasis Snare",
            "Super Villain Lockup",
            "Celebrate the Mountain-king",
            "Storm, Windrider",
        ] {
            deck.add(n, 1);
        }
        assert!(!swap_keeps_plan(
            &deck,
            &db,
            "Stasis Snare",
            "Ravening Warg",
            1
        ));
        assert!(swap_keeps_plan(
            &deck,
            &db,
            "Stasis Snare",
            "Sound the Trumpets",
            1
        ));
        assert!(swap_keeps_plan(&deck, &db, "Storm, Windrider", "Web Up", 1));
        let jc = without_filler(&coll, &db, None);
        assert_eq!(jc.owned("Crimson Operative"), 0);
        assert_eq!(jc.owned("Sol Ring"), 1);
    }
}
