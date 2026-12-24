//! Brings a whole Magic set into `sets/` and says how much of it the simulator plays.
//!
//! `cargo run --profile ci --example set_import -- TRK [options]`
//!
//! Downloads the set from Scryfall, writes `sets/TRK.json` (cards, the format of
//! data/cards.json), `sets/TRK.tokens.tsv` (token art) and the set's line in
//! `sets/index.tsv`, then writes the report. The set stays off (`src/sets.rs`).
//!
//! `--from <file>`  read Scryfall JSON from a file (a card list or search page) instead of
//!                  downloading; needs `--name` and `--released` for a set not in the index
//! `--all`          the set isn't out but its whole card list officially is: take every card
//! `--join-league`  the set joins the league: its cards go into cards.json and its tokens into
//!                  token_art.tsv (`--data`), and its own files are removed
//! `--report-only`  no import: report on the set's cards as they are
//! `--compare`      no writing: list where a downloaded league set differs from cards.json
//! `--previewed <file>` for a set that isn't out: cards known to be officially previewed though
//!                  Scryfall doesn't say so, one "name<TAB>where it was shown" a line
//! `--data <dir>`   data folder (default `data`), `--root <dir>` where `sets/` is (default here)
//! `--report <file>` where the report goes (default `research/sets/<CODE>.md`)
//!
//! Before a set's release only officially previewed cards are taken (all with `--all`), marked
//! as previews.
use msh_deckbuilder::card::Card;
use msh_deckbuilder::db::{CardDb, normalize};
use msh_deckbuilder::playtest::coverage::{Handling, card_coverage, keyword_base};
use msh_deckbuilder::sets::{self, SetInfo};
use msh_deckbuilder::{net, ratings, setdata};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn main() {
    if let Err(e) = run() {
        eprintln!("set_import: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let has = |k: &str| args.iter().any(|a| a == k);
    let code = args
        .first()
        .filter(|a| !a.starts_with('-'))
        .ok_or("which set? (its code, like TRK)")?
        .to_uppercase();
    let data = PathBuf::from(opt("--data").unwrap_or_else(|| "data".into()));
    // Where the set files live: `<root>/sets`.
    let root = PathBuf::from(opt("--root").unwrap_or_else(|| ".".into()));
    let league = CardDb::load_with_sets(&data.join("cards.json"), &[])?;

    if has("--report-only") {
        let info = sets::known(&root)
            .into_iter()
            .find(|s| s.code == code)
            .ok_or_else(|| format!("{code} hasn't been imported"))?;
        return report(&info, &sets::cards(&root, &code)?, &league, &HashMap::new(), &opt("--report"));
    }

    // The set itself, then one entry per printing.
    let known = sets::known(&root).into_iter().find(|s| s.code == code);
    let from = opt("--from");
    let set = match &from {
        Some(_) => Value::Null,
        None => setdata::get_json(&format!("{}/sets/{}", setdata::api(), code.to_lowercase()))?,
    };
    let field = |v: &str, k: &str, old: Option<String>| {
        opt(k).or_else(|| set[v].as_str().map(String::from)).or(old)
    };
    let info = SetInfo {
        name: field("name", "--name", known.as_ref().map(|s| s.name.clone()))
            .ok_or("give the set's name with --name")?,
        released: field("released_at", "--released", known.as_ref().map(|s| s.released.clone()))
            .ok_or("give the release date with --released YYYY-MM-DD")?,
        fetched: ratings::today(),
        code: code.clone(),
    };
    let prints = match &from {
        Some(f) => read_cards(Path::new(f))?,
        None => download(&code)?,
    };
    let mut shown: BTreeMap<String, String> = BTreeMap::new();
    if let Some(f) = opt("--previewed") {
        let text = std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?;
        for (name, place) in text.lines().filter_map(|l| l.split_once('\t')) {
            shown.insert(normalize(name), place.trim().to_string());
        }
    }
    let (picked, held_back) = pick(&prints, &code, &info, &shown, has("--all"));
    if picked.is_empty() {
        return Err(format!("no cards of {code} to bring in ({} not previewed yet)", held_back.len()));
    }
    // Scryfall fills in what boosters hold some time after release; until then every card
    // says no.
    let boosters_known = prints.iter().any(|v| v["booster"].as_bool() == Some(true));
    let cards: Vec<Card> =
        picked.iter().filter_map(|v| to_card(v, &info, boosters_known, &shown)).collect();

    if has("--compare") {
        compare(&cards, &league);
        return Ok(());
    }

    let dir = root.join("sets");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let write = |f: String, t: String| {
        std::fs::write(dir.join(&f), t).map_err(|e| format!("could not write {f}: {e}"))
    };
    let json = serde_json::to_string_pretty(&cards).map_err(|e| e.to_string())?;
    write(format!("{code}.json"), json + "\n")?;
    match tokens(&picked, from.is_none()) {
        Ok(t) if !t.is_empty() => write(format!("{code}.tokens.tsv"), t)?,
        Ok(_) => println!("No token art found."),
        Err(e) => println!("Token art was not updated: {e}"),
    }
    write_index(&dir.join("index.tsv"), &info)?;
    println!("{}: {} cards in {}", info.name, cards.len(), dir.join(format!("{code}.json")).display());
    if !held_back.is_empty() {
        println!(
            "Left out, not officially previewed: {} (once the whole card list is out, take them with --all)",
            held_back.join(", ")
        );
    }
    let keywords = picked
        .iter()
        .map(|v| (front_name(v), strings(&v["keywords"])))
        .collect();
    report(&info, &cards, &league, &keywords, &opt("--report"))?;
    if has("--join-league") {
        join_league(&root, &data, &code)?;
    }
    Ok(())
}

/// Moves the set from its own files into the league's: cards.json and token_art.tsv.
fn join_league(root: &Path, data: &Path, code: &str) -> Result<(), String> {
    let cards = sets::cards(root, code)?;
    let tokens = sets::token_art(root, code);
    let path = data.join("cards.json");
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let write = |p: &Path, t: String| std::fs::write(p, t).map_err(|e| format!("{}: {e}", p.display()));
    let text = read(&path)?;
    let league: Vec<Card> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let mut have: BTreeSet<String> = league.iter().map(|c| normalize(&c.name)).collect();
    let new: Vec<Card> =
        cards.into_iter().filter(|c| !c.is_basic() && have.insert(normalize(&c.name))).collect();
    if !new.is_empty() {
        // (Added at the end of the list: the cards already there keep their lines.)
        let list = text.trim_end().strip_suffix(']').ok_or("cards.json isn't a list")?.trim_end();
        let more = serde_json::to_string_pretty(&new).map_err(|e| e.to_string())?;
        let comma = if league.is_empty() { "" } else { "," };
        write(&path, format!("{list}{comma}{}\n", more.strip_prefix('[').unwrap_or(&more)))?;
    }
    let added = new.len();

    let art = data.join("token_art.tsv");
    let mut text = read(&art)?;
    let old: BTreeSet<String> = text.lines().map(String::from).collect();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for l in tokens.lines().filter(|l| !old.contains(*l)) {
        text += l;
        text.push('\n');
    }
    write(&art, text)?;

    // (The tests that every league card is played wait for this set's: `sets::unfinished`.)
    let dir = root.join("sets");
    let joined = dir.join(sets::JOINED);
    let mut codes = std::fs::read_to_string(&joined).unwrap_or_else(|_| {
        "# Sets that joined the league before all their cards were played as printed. Take a set off\n\
         # once its report has nothing left to do. Written by examples/set_import.rs.\n"
            .into()
    });
    if !codes.lines().any(|l| l == code) {
        codes += &format!("{code}\n");
        write(&joined, codes)?;
    }

    // The set's own files go last, once the league has everything.
    let index = dir.join("index.tsv");
    write(&index, without(&read(&index)?, code).join("\n") + "\n")?;
    for f in [format!("{code}.json"), format!("{code}.tokens.tsv")] {
        match std::fs::remove_file(dir.join(&f)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{f}: {e}")),
            _ => {}
        }
    }
    println!(
        "{code} joined the league: {added} cards added to {}. Next: research/NEW_SET_IMPORT.md, \"The day the list is out\".",
        path.display()
    );
    Ok(())
}

/// The index's lines, without the set's.
fn without(index: &str, code: &str) -> Vec<String> {
    index.lines().filter(|l| l.split('\t').next() != Some(code)).map(String::from).collect()
}

fn download(code: &str) -> Result<Vec<Value>, String> {
    let mut url = Some(format!(
        "{}/cards/search?q=e%3A{}&unique=prints&order=set",
        setdata::api(),
        code.to_lowercase()
    ));
    let mut out = Vec::new();
    while let Some(u) = url.take() {
        let page = setdata::get_json(&u)?;
        out.extend(page["data"].as_array().cloned().unwrap_or_default());
        if page["has_more"].as_bool() == Some(true) {
            url = page["next_page"].as_str().map(String::from);
        }
        // Scryfall asks for a pause between requests.
        std::thread::sleep(Duration::from_millis(120));
    }
    Ok(out)
}

fn read_cards(path: &Path) -> Result<Vec<Value>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    match v {
        Value::Array(a) => Ok(a),
        Value::Object(mut o) => match o.remove("data") {
            Some(Value::Array(a)) => Ok(a),
            _ => Err("expected a list of Scryfall cards".into()),
        },
        _ => Err("expected a list of Scryfall cards".into()),
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

fn front_name(v: &Value) -> String {
    let n = v["card_faces"][0]["name"].as_str().or(v["name"].as_str()).unwrap_or("");
    n.split(" // ").next().unwrap_or(n).to_string()
}

/// One printing per card: the plainest (in boosters, lowest collector number). Basic lands
/// are left out. Before release, so are cards without an official preview (returned by name),
/// unless `all` says the whole list is out.
fn pick(
    prints: &[Value],
    code: &str,
    info: &SetInfo,
    shown: &BTreeMap<String, String>,
    all: bool,
) -> (Vec<Value>, Vec<String>) {
    let rank = |v: &Value| {
        let num = v["collector_number"].as_str().unwrap_or("");
        let digits: String = num.chars().filter(|c| c.is_ascii_digit()).collect();
        (
            v["booster"].as_bool() == Some(false),
            v["promo"].as_bool() == Some(true),
            digits.parse::<u32>().unwrap_or(u32::MAX),
            num.to_string(),
        )
    };
    let previewed = |v: &Value| {
        all || !info.is_preview()
            || v["preview"]["previewed_at"].is_string()
            || shown.contains_key(&normalize(&front_name(v)))
    };
    let mut best: BTreeMap<String, &Value> = BTreeMap::new();
    let mut held: BTreeSet<String> = BTreeSet::new();
    for v in prints {
        let layout = v["layout"].as_str().unwrap_or("");
        let types = v["type_line"].as_str().unwrap_or("");
        if !v["set"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(code))
            || types.starts_with("Basic ")
            || layout.contains("token")
            || ["emblem", "art_series"].contains(&layout)
        {
            continue;
        }
        if !previewed(v) {
            held.insert(front_name(v));
            continue;
        }
        let key = normalize(&front_name(v));
        if best.get(&key).is_none_or(|b| rank(v) < rank(b)) {
            best.insert(key, v);
        }
    }
    held.retain(|n| !best.contains_key(&normalize(n)));
    let mut out: Vec<Value> = best.into_values().cloned().collect();
    out.sort_by_key(|v| rank(v).2);
    (out, held.into_iter().collect())
}

fn to_card(v: &Value, info: &SetInfo, boosters_known: bool, shown: &BTreeMap<String, String>) -> Option<Card> {
    let mut c = setdata::card_from_scryfall(v)?;
    if info.is_preview() {
        c.confidence = "partial".into();
        c.note = format!(
            "Preview of {} (out {}), from Scryfall on {}: the text may still change.",
            info.name, info.released, info.fetched
        );
        let source = shown.get(&normalize(&c.name)).map(String::as_str);
        if let Some(s) = source.or(v["preview"]["source_uri"].as_str()) {
            c.note += &format!(" Shown: {s}.");
        }
    }
    // (`packs::set_contents` leaves these out of boosters.)
    if boosters_known && v["booster"].as_bool() == Some(false) {
        c.note += " Product-only: not in boosters.";
    }
    if v["legalities"]["commander"].as_str() == Some("banned") {
        c.note += " Banned in Commander.";
    }
    Some(c)
}

/// The token table's lines (`data/token_art.tsv`): the tokens the cards link to.
fn tokens(cards: &[Value], online: bool) -> Result<String, String> {
    let mut makers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for v in cards {
        for p in v["all_parts"].as_array().into_iter().flatten() {
            if p["component"].as_str() == Some("token") {
                if let Some(id) = p["id"].as_str() {
                    let m = makers.entry(id.to_string()).or_default();
                    if !m.contains(&front_name(v)) {
                        m.push(front_name(v));
                    }
                }
            }
        }
    }
    if makers.is_empty() {
        return Ok(String::new());
    }
    if !online {
        return Err("it needs Scryfall".into());
    }
    let ids: Vec<&String> = makers.keys().collect();
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut lines = Vec::new();
    for group in ids.chunks(75) {
        let ask = serde_json::json!({
            "identifiers": group.iter().map(|id| serde_json::json!({"id": id})).collect::<Vec<_>>()
        });
        let text = net::post_text(
            &format!("{}/cards/collection", setdata::api()),
            &[
                ("User-Agent", "MSHDeckbuilder/0.5 (personal deck builder)"),
                ("Accept", "application/json"),
                ("Content-Type", "application/json"),
            ],
            &ask.to_string(),
            32 * 1024 * 1024,
        )
        .map_err(|e| e.to_string())?;
        let page: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        for t in page["data"].as_array().into_iter().flatten() {
            let face = if t["card_faces"].is_array() { &t["card_faces"][0] } else { t };
            let get = |k: &str| face[k].as_str().or(t[k].as_str()).unwrap_or("").to_string();
            let at = format!("{}/{}", get("set"), get("collector_number"));
            let colors = if face["colors"].is_array() { &face["colors"] } else { &t["colors"] };
            lines.push(format!(
                "T\t{at}\t{}\t{}\t{}\t{}\t{}\t{}",
                get("name"),
                get("type_line"),
                get("power"),
                get("toughness"),
                strings(colors).concat(),
                strings(&t["keywords"]).join(",")
            ));
            found.insert(get("id"), at);
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    lines.sort();
    for (id, at) in &found {
        for card in &makers[id] {
            lines.push(format!("C\t{card}\t{at}"));
        }
    }
    Ok(lines.join("\n") + "\n")
}

fn write_index(path: &Path, info: &SetInfo) -> Result<(), String> {
    let old = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines = without(&old, &info.code);
    lines.push(format!("{}\t{}\t{}\t{}", info.code, info.name, info.released, info.fetched));
    std::fs::write(path, lines.join("\n") + "\n").map_err(|e| e.to_string())
}

fn compare(cards: &[Card], league: &CardDb) {
    let (mut same, mut missing, mut differ) = (0, Vec::new(), 0);
    for c in cards {
        let Some(o) = league.get(&c.name) else {
            missing.push(c.name.clone());
            continue;
        };
        let parts = [
            ("cost", c.mana_cost == o.mana_cost, &o.mana_cost, &c.mana_cost),
            ("types", c.type_line == o.type_line, &o.type_line, &c.type_line),
            ("text", c.oracle_text == o.oracle_text, &o.oracle_text, &c.oracle_text),
            ("rarity", c.rarity == o.rarity, &o.rarity, &c.rarity),
        ];
        let stats = (&c.power, &c.toughness, &c.loyalty) == (&o.power, &o.toughness, &o.loyalty)
            && c.color_identity == o.color_identity;
        if stats && parts.iter().all(|p| p.1) {
            same += 1;
            continue;
        }
        differ += 1;
        println!("{}", c.name);
        if !stats {
            println!("  P/T, loyalty or colour identity");
        }
        for (what, _, a, b) in parts.iter().filter(|p| !p.1) {
            println!("  {what}\n    ours: {a:?}\n    new:  {b:?}");
        }
    }
    println!("{same} the same, {differ} differ, {} not in cards.json: {}", missing.len(), missing.join(", "));
}

/// A mechanic a card names: from Scryfall's keyword list, or read off the text.
fn mechanics(c: &Card, scryfall: &HashMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = c.parsed().keywords.iter().cloned().collect();
    match scryfall.get(&c.name) {
        Some(k) => out.extend(k.iter().map(|k| k.to_lowercase())),
        None => {
            for line in c.oracle_text.lines().filter(|l| !l.starts_with("// Back face")) {
                // "Station (reminder text)", "Warp {2}{R} (...)", "Landfall - Whenever ..."
                let head = line.split(['(', '{', '—']).next().unwrap_or("").trim();
                let named = head.len() < line.trim().len()
                    && head.split_whitespace().count() <= 2
                    && head.starts_with(|c: char| c.is_ascii_uppercase())
                    && head.chars().all(|c| c.is_ascii_alphabetic() || c == ' ' || c == '-');
                if named {
                    out.insert(head.to_lowercase());
                }
            }
        }
    }
    // Keyword actions, by their reminder text: "(To assimilate a card, ...".
    for part in c.oracle_text.split("(To ").skip(1) {
        if let Some(verb) = part.split([' ', ',']).next().filter(|v| v.len() > 2) {
            out.insert(verb.to_lowercase());
        }
    }
    out
}

/// Words of the card's rules text, without reminder text, names (capitals) and quotes.
fn plain_words(c: &Card) -> BTreeSet<String> {
    let mut text = String::new();
    let mut depth = 0;
    for ch in c.oracle_text.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => text.push(ch),
            _ => {}
        }
    }
    text.split(|c: char| !c.is_alphabetic())
        .filter(|w| w.len() > 3 && w.chars().all(|c| c.is_ascii_lowercase()))
        .map(String::from)
        .collect()
}

/// "Landfall — Whenever...", "• Sensors — Draw two cards": a label with no rules of its own.
fn is_label(c: &Card, m: &str) -> bool {
    c.oracle_text.lines().any(|l| {
        let l = l.trim_start_matches(['•', ' ']).to_lowercase();
        l.strip_prefix(m).is_some_and(|r| r.starts_with(" —"))
    })
}

/// The mechanic without its cost or number ("ward {2}" -> "ward").
fn base_name(m: &str) -> String {
    let m = keyword_base(m).unwrap_or(m);
    m.split(['{', '—']).next().unwrap_or(m).trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ').to_string()
}

fn contains_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric());
        edge(text[..i].chars().next_back()) && edge(text[i + word.len()..].chars().next())
    })
}

fn report(
    info: &SetInfo,
    cards: &[Card],
    league: &CardDb,
    keywords: &HashMap<String, Vec<String>>,
    to: &Option<String>,
) -> Result<(), String> {
    // A mechanic is new when no league card has it and the engine's keyword list lacks it.
    let texts: Vec<String> = league.cards.iter().map(|c| c.oracle_text.to_lowercase()).collect();
    // Each card's verdict against its printed text, kept by hand.
    let verdicts = format!("{}_verdicts.tsv", info.code);
    let checked = std::fs::read_to_string(Path::new("research/sets").join(&verdicts)).unwrap_or_default();
    let checked: HashMap<String, String> = checked
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some((normalize(f.next()?), f.next()?.to_string()))
        })
        .collect();
    let exact = |c: &Card| checked.get(&normalize(&c.name)).is_some_and(|v| v == "exact");
    let named = |c: &Card| -> BTreeSet<String> { mechanics(c, keywords).iter().map(|m| base_name(m)).collect() };
    // What a card with a test plays as printed isn't new to the engine.
    let played: BTreeSet<String> = cards.iter().filter(|c| exact(c)).flat_map(|c| named(c)).collect();
    let mut is_new: BTreeMap<String, bool> = BTreeMap::new();
    let mut users: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut labels: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut words: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut groups: [Vec<(&Card, String)>; 4] = Default::default();
    let mut reasons: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for c in cards {
        if league.get(&c.name).is_some() {
            groups[3].push((c, String::new()));
            continue;
        }
        let mut news = Vec::new();
        for w in plain_words(c) {
            words.entry(w).or_default().push(&c.name);
        }
        for m in named(c) {
            // ("typecycling" and the like are cycling, which is played.)
            if m.is_empty() || m.contains("cycling") {
                continue;
            }
            if is_label(c, &m) {
                labels.entry(m).or_default().push(&c.name);
                continue;
            }
            let new = *is_new.entry(m.clone()).or_insert_with(|| {
                !played.contains(&m) && keyword_base(&m).is_none() && !texts.iter().any(|t| contains_word(t, &m))
            });
            if new {
                users.entry(m.clone()).or_default().push(&c.name);
                news.push(m);
            }
        }
        let cov = card_coverage(c);
        let mut status = cov.status;
        let mut why: Vec<String> = news.iter().map(|m| format!("new mechanic: {m}")).collect();
        // The reader can take a new mechanic's words for something it knows.
        if !news.is_empty() {
            status = status.max(Handling::Approx);
        }
        for p in cov.parts.iter().filter(|p| p.handling != Handling::Exact) {
            why.push(format!("\"{}\": {}", p.text.replace('\n', " "), p.notes));
            let key = match p.handling {
                Handling::None => format!("not played: {}", gap(p)),
                _ => format!("approximated: {}", gap(p)),
            };
            let v = reasons.entry(key).or_default();
            if v.last() != Some(&c.name.as_str()) {
                v.push(&c.name);
            }
        }
        // Not one part of the card is read: nothing of it is played.
        let nothing = !cov.parts.is_empty() && cov.parts.iter().all(|p| p.handling == Handling::None);
        let g = match status {
            Handling::Exact => 0,
            _ if nothing => 2,
            _ => 1,
        };
        groups[g].push((c, why.join("; ")));
    }
    let ranked = |m: BTreeMap<String, Vec<&str>>| {
        let mut v: Vec<(String, Vec<String>)> =
            m.into_iter().map(|(k, c)| (k, c.into_iter().map(String::from).collect())).collect();
        v.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        v
    };
    let mut out = format!(
        "# {} ({}): what the simulator plays\n\nWritten by `examples/set_import.rs`; cards fetched {}, set out {}{}.\nOff by default (`data/sets_on.txt`).\n\n",
        info.name,
        info.code,
        info.fetched,
        info.released,
        if info.is_preview() { " (previews only)" } else { "" }
    );
    out += &format!(
        "| | Cards |\n|---|---|\n| Read in full, each part played exactly | {} |\n| Partly played | {} |\n| Not played at all | {} |\n| Already in the league database | {} |\n| Total | {} |\n\n",
        groups[0].len(), groups[1].len(), groups[2].len(), groups[3].len(), cards.len()
    );
    out += "\"Read in full\" is the parser's own verdict. Each card still needs a test against its printed text\nbefore it counts as exact.\n\n";
    if !checked.is_empty() {
        let n = |v: &str| checked.values().filter(|x| *x == v).count();
        out += &format!(
            "Checked card by card (`{verdicts}`): {} exact, each named by a test in play; {} partial; {} missing",
            n("exact"), n("partial"), n("missing")
        );
        let new = cards.iter().filter(|c| !checked.contains_key(&normalize(&c.name)) && league.get(&c.name).is_none());
        out += &match new.count() {
            0 => ".\n\n".to_string(),
            k => format!("; {k} not checked yet.\n\n"),
        };
    }
    out += "## New mechanics, most cards first\n\n";
    let users = ranked(users);
    if users.is_empty() {
        out += "None.\n";
    }
    for (m, c) in &users {
        out += &format!("- **{}** ({}): {}\n", m, c.len(), c.join("; "));
    }
    labels.retain(|m, c| c.len() > 1 && !texts.iter().any(|t| contains_word(t, m)));
    if !labels.is_empty() {
        out += "\n## New ability words, a label with no rules of its own\n\n";
        for (m, c) in ranked(labels) {
            out += &format!("- {} ({}): {}\n", m, c.len(), c.join("; "));
        }
    }
    words.retain(|w, c| {
        c.len() > 1 && !users.iter().any(|(m, _)| m == w) && !texts.iter().any(|t| contains_word(t, w))
    });
    if !words.is_empty() {
        out += "\n## Words no league card uses, on two cards or more\n\n";
        for (w, c) in ranked(words) {
            out += &format!("- {} ({}): {}\n", w, c.len(), c.join("; "));
        }
    }
    out += "\n## What stops the other cards, most cards first\n\n";
    for (r, c) in ranked(reasons) {
        let shown = c.iter().take(8).cloned().collect::<Vec<_>>().join("; ");
        let more = if c.len() > 8 { format!("; and {} more", c.len() - 8) } else { String::new() };
        out += &format!("- {} ({}): {}{}\n", r, c.len(), shown, more);
    }
    for (title, g) in ["Read in full", "Partly played", "Not played at all", "Already in the league database"]
        .iter()
        .zip(&groups)
    {
        out += &format!("\n## {title}\n\n");
        for (c, why) in g {
            out += &format!("- {}{}{}\n", c.name, if why.is_empty() { "" } else { ": " }, why);
        }
    }
    let path = to.clone().unwrap_or_else(|| format!("research/sets/{}.md", info.code));
    if let Some(d) = Path::new(&path).parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, &out).map_err(|e| format!("could not write {path}: {e}"))?;
    println!(
        "Read in full {}, partly {}, not at all {}, already there {}. New mechanics: {}.\nReport: {path}",
        groups[0].len(),
        groups[1].len(),
        groups[2].len(),
        groups[3].len(),
        if users.is_empty() {
            "none".into()
        } else {
            users.iter().map(|(m, c)| format!("{} ({})", m, c.len())).collect::<Vec<_>>().join(", ")
        }
    );
    Ok(())
}

/// The kind of gap a part is, for grouping.
fn gap(p: &msh_deckbuilder::playtest::coverage::Part) -> String {
    match p.trigger.as_str() {
        "unparsed" => "text the reader skips".into(),
        "keyword" => format!("keyword {}", base_name(&p.text)),
        t if p.notes.contains("trigger event never fires") => format!("{t}, trigger not known"),
        t if p.notes.contains("no parsed effect") => format!("{t}, effect not known"),
        t => format!("{t}, {}", p.notes.split(['|', ':']).next().unwrap_or("").trim()),
    }
}
