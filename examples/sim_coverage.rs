//! How the game simulator handles every card in the database:
//! `cargo run --release --example sim_coverage -- <data dir>`.
//!
//! Counts each trigger, condition, effect, keyword and special rule the parser reads,
//! and says whether the simulator plays it exactly, approximately, or not at all.
//!
//! `--gaps <deck file>...`: the abilities with a target in those decks that still choose
//! on resolution (stack step S3a), grouped by why (`compile::AnnounceGap`), the shapes the
//! most decks hold first.
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::compile::{self, Cond, Ev, Trig};
use msh_deckbuilder::playtest::coverage::{card_coverage, cond_name, keyword_base, trig_name};
use msh_deckbuilder::playtest::coverage_audit;
use msh_deckbuilder::playtest::effect_handling;
use std::collections::BTreeMap;

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "data".into()));
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let mut triggers: BTreeMap<String, (&str, u32)> = BTreeMap::new();
    let mut conds: BTreeMap<String, (&str, u32)> = BTreeMap::new();
    // Effect kind -> (the kind's note, count per final handling: the coverage audit's
    // verdict for the ability where it has one, else the kind's default).
    let mut effects: BTreeMap<String, (&str, BTreeMap<&str, u32>)> = BTreeMap::new();
    let mut keywords: BTreeMap<String, (&str, u32)> = BTreeMap::new();
    let mut rules: BTreeMap<String, (&str, u32)> = BTreeMap::new();
    let mut totals: BTreeMap<&str, u32> = BTreeMap::new();
    let mut unread_events: Vec<String> = Vec::new();
    let mut chance_texts: Vec<String> = Vec::new();
    // Stack step S3a: abilities that choose their targets on announcement so far.
    let (mut targeting, mut announced, mut announced_on_stack) = (0u32, 0u32, 0u32);
    let mut announced_names: Vec<String> = Vec::new();
    for card in &db.cards {
        let c = compile::compile(card);
        let back = c.back.iter().flat_map(|b| b.abilities.iter());
        targeting += c
            .abilities
            .iter()
            .chain(c.back.iter().flat_map(|b| b.abilities.iter()))
            .filter(|a| !matches!(a.trig, Trig::Static) && compile::targets_on_its_own(a))
            .count() as u32;
        announced_on_stack += c
            .abilities
            .iter()
            .chain(c.back.iter().flat_map(|b| b.abilities.iter()))
            .filter(|a| compile::announces_on_stack(&a.trig) && compile::announce_slots(a).is_some())
            .count() as u32;
        if compile::announced_spell(&c).is_some() {
            announced += 1;
            announced_names.push(card.name.clone());
        }
        for a in c.abilities.iter().chain(back) {
            let (t, how) = trig_name(&a.trig);
            triggers.entry(t).or_insert((how, 0)).1 += 1;
            if let Trig::Event(Ev::Other, _) = a.trig {
                unread_events.push(format!("{}: {}", card.name, a.text));
            }
            if matches!(a.cond, Cond::Chance(_)) {
                chance_texts.push(format!("{}: {}", card.name, a.text));
            }
            let (cn, chow) = cond_name(&a.cond);
            conds.entry(cn).or_insert((chow, 0)).1 += 1;
            let verdict = coverage_audit::audited(&card.name, &a.text).map(|v| v.how.label());
            for e in &a.effects {
                let (default_how, note) = effect_handling(e);
                let how = verdict.unwrap_or(default_how);
                let name = match e {
                    msh_deckbuilder::abilities::Effect::Rule(l) => {
                        rules.entry(l.clone()).or_insert((how, 0)).1 += 1;
                        "Rule (see below)".to_string()
                    }
                    other => {
                        let d = format!("{:?}", other);
                        d.split([' ', '(', '{']).next().unwrap_or(&d).to_string()
                    }
                };
                let note_row = if name.starts_with("Rule") {
                    "special rules: each listed below"
                } else {
                    note
                };
                *effects.entry(name).or_insert((note_row, BTreeMap::new())).1.entry(how).or_default() += 1;
                *totals.entry(how).or_default() += 1;
            }
        }
        for k in &card.parsed().keywords {
            let base = keyword_base(k);
            let (name, how) = match base {
                Some("sneak") => ("sneak".to_string(), "approximated"),
                Some(b) => (b.to_string(), "exact"),
                None if k.contains("cycling") => {
                    ("typecycling (land / creature type)".to_string(), "exact")
                }
                None => (k.clone(), "no effect"),
            };
            keywords.entry(name).or_insert((how, 0)).1 += 1;
        }
    }
    // (Per ability: the audit's verdict where it has one, else the effect kind's default -
    // the same reading as each card's status.)
    println!("== Effects ({} total; exact / approximated / not simulated per ability)", totals.values().sum::<u32>());
    for (k, (note, hows)) in &effects {
        let n: u32 = hows.values().sum();
        let get = |h: &str| hows.get(h).copied().unwrap_or(0);
        println!(
            "  {:<16} {:>5}  {:>4} / {:>3} / {:>3}  {}",
            k,
            n,
            get("exact"),
            get("approximated"),
            get("not simulated") + get("no effect"),
            note
        );
    }
    for (how, n) in &totals {
        println!("  -> {}: {}", how, n);
    }
    println!("\n== Special rules (Effect::Rule)");
    for (k, (how, n)) in &rules {
        println!("  {:>4}  {:<13} {}", n, how, k);
    }
    println!("\n== Triggers");
    for (k, (how, n)) in &triggers {
        println!("  {:>5}  {:<13} {}", n, how, k);
    }
    println!("\n== Conditions");
    for (k, (how, n)) in &conds {
        println!("  {:>5}  {:<13} {}", n, how, k);
    }
    println!("\n== Keywords");
    for (k, (how, n)) in &keywords {
        println!("  {:>5}  {:<13} {}", n, how, k);
    }
    if std::env::args().any(|a| a == "--chance") {
        println!("\n== Conditions decided by chance ({})", chance_texts.len());
        for t in &chance_texts {
            println!("  {}", t.chars().take(170).collect::<String>());
        }
    }
    if let Some(i) = std::env::args().position(|a| a == "--gaps") {
        let files: Vec<String> = std::env::args().skip(i + 1).take_while(|a| !a.starts_with("--")).collect();
        gaps(&db, &files);
    }
    if let Some(i) = std::env::args().position(|a| a == "--tsv") {
        let out = std::env::args().nth(i + 1).expect("--tsv <file>");
        let groups = std::env::args()
            .position(|a| a == "--groups")
            .and_then(|i| std::env::args().nth(i + 1));
        write_tsv(&db, &out, groups.as_deref());
    }
    println!(
        "\n== Targets on announcement (stack step S3a): {} of {} abilities with a target",
        announced, targeting
    );
    println!("  {}", announced_names.join(", "));
    println!(
        "  and {} triggered and activated abilities, which choose as they go on the stack",
        announced_on_stack
    );
    if !unread_events.is_empty() {
        println!(
            "\n== Events the simulator doesn't fire ({})",
            unread_events.len()
        );
        for e in unread_events.iter().take(40) {
            println!("  {}", e.chars().take(150).collect::<String>());
        }
    }
}

/// The abilities with a target in these decks that choose on resolution, by reason.
fn gaps(db: &CardDb, files: &[String]) {
    let by_name: BTreeMap<&str, &msh_deckbuilder::card::Card> =
        db.cards.iter().map(|c| (c.name.as_str(), c)).collect();
    // reason -> card -> (decks holding it, text)
    let mut out: BTreeMap<String, BTreeMap<String, (u32, String)>> = BTreeMap::new();
    for f in files {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{f}: {e}"));
        let mut seen = std::collections::BTreeSet::new();
        for line in text.lines() {
            let Some((n, name)) = line.trim().split_once(' ') else { continue };
            if n.parse::<u32>().is_err() || !seen.insert(name.to_string()) {
                continue;
            }
            let Some(card) = by_name.get(name) else { continue };
            let c = compile::compile(card);
            for a in c.abilities.iter().chain(c.back.iter().flat_map(|b| b.abilities.iter())) {
                // (A modal ability's targets are in its modes, `compile::mode_slots`.)
                let late_modes = a.modal
                    && !a.modes_announce
                    && a.mode_views.iter().any(|v| v.text.contains("target"));
                if matches!(a.trig, Trig::Static) || !late_modes && !compile::targets_on_its_own(a) {
                    continue;
                }
                if a.modes_announce {
                    continue;
                }
                // ("You may choose new targets for the copy" is no target of the ability's,
                // and neither is what an ability in quotes targets.)
                let own: String = a.text.split('"').step_by(2).collect();
                let own = own.replace("choose new targets for", "").replace("casts a spell that targets", "").replace("cast a spell that targets", "").replace("spell that targets", "");
                if !late_modes && !own.contains("target") {
                    continue;
                }
                // (A spell's ability announces only as the card's one spell ability:
                // `compile::announced_spell`.)
                let back = !c.abilities.iter().any(|x| std::ptr::eq(x, a));
                let own_spell = matches!(a.trig, Trig::Spell)
                    && ![(false, false, false, false), (true, false, false, false), (false, true, false, false), (false, false, true, false), (false, false, false, true)]
                        .iter()
                        .any(|&(kicked, gift, teamwork, from_graveyard)| {
                            let how = compile::CastAs { kicked, gift, teamwork, from_graveyard };
                            compile::announced_face_as(&c, back, how).is_some_and(|x| std::ptr::eq(x, a))
                        });
                // (Paid as it resolves, "when you do": its reflexive trigger announces,
                // `compile::reflexive_view`.)
                let reflexive = compile::reflexive_view(a);
                let g = match compile::announce_slots_or_gap(reflexive.as_ref().unwrap_or(a)) {
                    Ok(_) if own_spell && reflexive.is_none() => None,
                    Ok(_) => continue,
                    Err(g) => Some(g),
                };
                let Some(g) = g else {
                    let e = out
                        .entry("several spell abilities".to_string())
                        .or_default()
                        .entry(card.name.clone())
                        .or_insert((0, a.text.to_string()));
                    e.0 += 1;
                    continue;
                };
                let why = match g {
                    compile::AnnounceGap::Effect(k) | compile::AnnounceGap::NotPlain(k) => {
                        let e = format!("{:?}", a.effects[k]);
                        let kind: String = e.chars().take_while(|c| c.is_alphanumeric()).collect();
                        let what = if matches!(g, compile::AnnounceGap::Effect(_)) { "effect" } else { "target of" };
                        format!("{what} {kind}")
                    }
                    other => format!("{other:?}"),
                };
                let e = out.entry(why).or_default().entry(card.name.clone()).or_insert((0, a.text.to_string()));
                e.0 += 1;
            }
        }
    }
    let mut rows: Vec<(u32, String, BTreeMap<String, (u32, String)>)> = out
        .into_iter()
        .map(|(k, v)| (v.values().map(|x| x.0).sum(), k, v))
        .collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    println!("\n== Still chosen on resolution, in {} decks (deck slots, reason)", files.len());
    for (n, why, cards) in rows {
        println!("  {:>4}  {}", n, why);
        let mut cs: Vec<_> = cards.into_iter().collect();
        cs.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
        // (GAPS_ALL=1: every card of the shape, not the first 12.)
        let shown = if std::env::var_os("GAPS_ALL").is_some() { usize::MAX } else { 12 };
        for (name, (k, text)) in cs.iter().take(shown) {
            println!("        {:>2}  {}: {}", k, name, text.chars().take(110).collect::<String>());
        }
    }
}

/// Per card and ability: the text, how it is parsed and how the simulator plays it
/// (`playtest::coverage`).
fn write_tsv(db: &CardDb, path: &str, groups: Option<&str>) {
    use std::fmt::Write as _;
    let group: BTreeMap<String, String> = groups
        .and_then(|g| std::fs::read_to_string(g).ok())
        .map(|t| {
            t.lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(n, g)| (n.to_string(), g.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let mut tsv = String::from(
        "card\tset\tgroup\tcard_status\tability\ttrigger\ttext\tparsed_as\thandling\tnotes\n",
    );
    let mut totals: BTreeMap<(String, &str), u32> = BTreeMap::new();
    for card in &db.cards {
        let cov = card_coverage(card);
        let status = cov.status.code();
        let g = group
            .get(&card.name)
            .map(String::as_str)
            .unwrap_or("e_other");
        *totals.entry((g.to_string(), status)).or_default() += 1;
        *totals.entry(("all".to_string(), status)).or_default() += 1;
        for p in &cov.parts {
            let _ = writeln!(
                tsv,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                card.name,
                card.set,
                g,
                status,
                p.id,
                p.trigger,
                p.text.replace(['\t', '\n'], " "),
                p.parsed_as.replace(['\t', '\n'], " "),
                p.handling.code(),
                p.notes.replace(['\t', '\n'], " ")
            );
        }
    }
    std::fs::write(path, tsv).expect("write tsv");
    println!("\n== Cards by worst handling (TSV: {})", path);
    for ((g, h), n) in totals {
        println!("  {:<14} {:<7} {}", g, h, n);
    }
}
