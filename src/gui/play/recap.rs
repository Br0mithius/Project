//! Reading the engine's log for the table: log lines and prompts in plain words, and what
//! happened since your last move, grouped by whose turn it was. Text only: nothing here
//! touches the game.

use crate::playtest::human::ActOption;

/// "9/9", "-1/4", "*/3".
fn is_stat(w: &str) -> bool {
    let mut parts = w.split('/');
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '*');
    matches!((parts.next(), parts.next(), parts.next()), (Some(a), Some(b), None) if ok(a) && ok(b))
}

/// "P3", "P3's", "(P3)" ... -> the text before, the player, the text after.
fn seat_word(w: &str) -> Option<(&str, usize, &str)> {
    let at = w.find('P')?;
    let (head, rest) = (&w[..at], &w[at + 1..]);
    if head.chars().any(|c| c.is_alphanumeric()) {
        return None;
    }
    let n = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    let tail = &rest[n..];
    if n == 0 || tail.chars().next().is_some_and(|c| c.is_alphanumeric()) {
        return None;
    }
    Some((head, rest[..n].parse().ok()?, tail))
}

/// "casts" -> "cast", for a sentence about you.
fn second_person(verb: &str) -> String {
    match verb {
        "doesn't" => "don't".into(),
        "is" => "are".into(),
        "has" => "have".into(),
        "was" => "were".into(),
        v if ["sses", "shes", "ches", "xes"].iter().any(|e| v.ends_with(e)) => v[..v.len() - 2].into(),
        v if v.ends_with('s') && !v.ends_with("ss") => v[..v.len() - 1].into(),
        v => v.into(),
    }
}

pub(super) fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// `{c}{w}` -> `{C}{W}` (the engine keeps rules text in lower case).
fn upper_symbols(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for c in s.chars() {
        inside = (inside || c == '{') && c != '}';
        out.extend(if inside { c.to_uppercase().collect::<Vec<_>>() } else { vec![c] });
    }
    out
}

/// Names the players in a sentence from your side: "P0 draws X" -> "You draw X", "(P0)" ->
/// "(yours)", "P0's" -> "your"; the others stay "P2".
fn from_your_side(line: &str, seat: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut verb_next = false;
    // "P0 opening hand #1: ..." is a noun, not something you do.
    let line = &line.replace(&format!("P{} opening hand", seat), "Your opening hand");
    for w in line.split(' ') {
        match seat_word(w) {
            Some((head, p, tail)) if p == seat => {
                let first = out.iter().all(|w| w.is_empty() || w == "(");
                let word = if tail.starts_with("'s") {
                    format!("your{}", &tail[2..])
                } else if head.ends_with('(') && tail.starts_with(')') {
                    format!("yours{}", tail)
                } else {
                    verb_next = first || head.ends_with('(');
                    format!("you{}", tail)
                };
                out.push(format!("{}{}", head, if first && head.is_empty() { capital(&word) } else { word }));
                continue;
            }
            _ if verb_next => out.push(second_person(w)),
            _ => out.push(w.to_string()),
        }
        verb_next = false;
    }
    out.join(" ")
}

/// "*** P0 is ELIMINATED in round 7 (P1's turn): combat damage by P1 | life ...": who, when
/// and why ("combat damage from P1").
pub(super) fn knocked_out(line: &str) -> Option<(usize, u32, String)> {
    let (who, rest) = line.split_once("*** P")?.1.split_once(" is ELIMINATED in round ")?;
    let (round, rest) = rest.split_once(' ')?;
    let why = rest.split_once("): ")?.1.split(" | ").next()?;
    let why = match why.split_once(" by P") {
        Some((how, by)) => format!("{} from P{}", how, by),
        None if why.starts_with("other") => "an effect".to_string(),
        None => why.to_string(),
    };
    Some((who.parse().ok()?, round.parse().ok()?, why))
}

/// A log line in plain words (its round already cut off): without the bots' scores, mana
/// arithmetic and "~" for the card's own name.
pub(super) fn tidy_line(line: &str, seat: usize) -> String {
    if let Some((p, _, why)) = knocked_out(line) {
        return from_your_side(&format!("P{} is out of the game: {}", p, why), seat);
    }
    let mut s = line.trim_start().to_string();
    // The targeting rules' scores: "... targets X 9/9 (P1) v31.1 | passed over: ...".
    if let Some(at) = s.find(" | passed over:") {
        s.truncate(at);
    }
    if let Some(at) = s.rfind(" v") {
        let score = &s[at + 2..];
        if !score.is_empty() && score.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') {
            s.truncate(at);
        }
    }
    // An unknown cause.
    if let Some(r) = s.strip_suffix(" (?)").map(str::len) {
        s.truncate(r);
    }
    // "casts X (MV 3) ... for {1}{B}{B} = 3, 1 mana left" -> "casts X ... for {1}{B}{B}".
    if s.contains(" casts ") {
        if let Some(at) = s.find(" (MV ") {
            if let Some(end) = s[at..].find(')') {
                s.replace_range(at..at + end + 1, "");
            }
        }
        if let (Some(a), Some(b)) = (s.rfind(" = "), s.rfind(" mana left")) {
            if a < b {
                s.replace_range(a..b + " mana left".len(), "");
            }
        }
        if let Some(at) = s.find(" (commander cast #") {
            if let Some(end) = s[at..].find(')') {
                s.replace_range(at..at + end + 1, "");
            }
        }
    }
    // "plays land Swamp (tapped) -> 3 lands, 3 mana available".
    if s.contains(" plays land ") {
        if let Some(at) = s.find(" -> ") {
            s.truncate(at);
        }
        s = s.replacen(" plays land ", " plays ", 1).replacen(" (untapped)", "", 1);
    }
    // "resolves X: when ~ enters, ..." names the card once more.
    if s.contains('~') {
        let name = s
            .split_once(" resolves ")
            .or_else(|| s.split_once(" activates "))
            .and_then(|(_, r)| r.split_once(": "))
            .map(|(n, _)| card_only(n).to_string());
        s = s.replace('~', name.as_deref().map_or("it", short_name));
    }
    upper_symbols(&from_your_side(&s, seat))
}

/// "Thanos, the Mad Titan" -> "Thanos" (how a card's own text calls a legend).
fn short_name(name: &str) -> &str {
    name.split(", ").next().unwrap_or(name)
}

/// "Gollum, Riddle Master 3/1 (P3)" -> "Gollum, Riddle Master".
fn card_only(s: &str) -> &str {
    let mut s = s.trim();
    if let Some((head, last)) = s.rsplit_once(' ') {
        if seat_word(last).is_some() && last.starts_with('(') {
            s = head;
        }
    }
    if let Some((head, last)) = s.rsplit_once(' ') {
        if is_stat(last) || last.starts_with('[') && last.ends_with(']') {
            s = head;
        }
    }
    s
}

/// A question in plain words: the card's name for "~", mana symbols as printed, "Choose a
/// target" for "choose 1 target(s)", and no "4/4 (P0)" after your own cards.
pub(super) fn tidy_prompt(prompt: &str, seat: usize) -> String {
    let mut s = prompt.to_string();
    if let Some(name) = prompt.split_once(": \"").map(|(n, _)| card_only(n).to_string()) {
        s = s.replace('~', short_name(&name));
    }
    // Your own permanent's size and seat.
    let mine = format!("(P{})", seat);
    let mut words: Vec<String> = Vec::new();
    for w in s.split(' ') {
        if let Some(rest) = w.strip_prefix(mine.as_str()) {
            if words.last().is_some_and(|l| is_stat(l)) {
                words.pop();
            }
            if let Some(l) = words.last_mut() {
                l.push_str(rest);
            }
            continue;
        }
        words.push(w.to_string());
    }
    s = words.join(" ");
    for (from, to) in [
        ("choose up to 1 target(s)", "choose up to one target"),
        ("choose 1 target(s)", "choose a target"),
        ("target(s)", "targets"),
        ("1 card(s)", "1 card"),
        ("card(s)", "cards"),
        ("permanent(s)", "permanents"),
        ("mode(s)", "modes"),
    ] {
        s = s.replace(from, to);
    }
    // `Card: "text" - choose a target` -> the text, then what to do, as sentences.
    if let Some((head, rest)) = s.split_once(": \"") {
        if let Some((text, todo)) = rest.rsplit_once("\" - ") {
            // A long text comes cut off ("... if an instant ..."): up to its last whole
            // sentence, when there is one.
            let whole = match text.strip_suffix("...").or_else(|| text.strip_suffix('…')) {
                Some(cut) => cut.rfind(". ").map_or(text, |at| &cut[..at]),
                None => text.trim_end_matches('.'),
            };
            let text: Vec<String> = whole.split(". ").map(capital).collect();
            let stop = if todo.ends_with('?') { "" } else { "." };
            let end = if whole.ends_with("...") { "" } else { "." };
            s = format!("{}: {}{} {}{}", head, text.join(". "), end, capital(todo), stop);
        }
    }
    upper_symbols(&s)
}

/// An answer in a list: "double target creature's power..." starts with a capital.
pub(super) fn tidy_option(o: &str) -> String {
    capital(&upper_symbols(o))
}

/// The mana symbols of a cost in a fixed order, "{G/U}" and "{U/G}" alike; not {T}, nor {0}.
fn mana_in(cost: &str) -> Vec<String> {
    let mut out: Vec<String> = cost
        .split('{')
        .skip(1)
        .filter_map(|s| s.split_once('}'))
        .map(|(s, _)| s.to_uppercase())
        .filter(|s| s != "0" && (s.parse::<u32>().is_ok() || s.split('/').all(|c| "WUBRGCXSP2".contains(c))))
        .map(|s| {
            let mut parts: Vec<&str> = s.split('/').collect();
            parts.sort_unstable();
            parts.join("/")
        })
        .collect();
    out.sort_unstable();
    out
}

/// An action's button: "{5}{W}{W}: Put a +1/+1 counter on Captain Marvel" for an ability (its
/// card's name in front only when `named`), or "Cast Opt  {U}".
pub(super) fn action_label(a: &ActOption, named: bool) -> String {
    let ability = a
        .card
        .as_deref()
        .and_then(|n| Some((n, a.label.strip_prefix(n)?.strip_prefix(": ")?)));
    let Some((name, text)) = ability else {
        return if a.cost.is_empty() { a.label.clone() } else { format!("{}  {}", a.label, a.cost) };
    };
    let text = upper_symbols(&text.replace('~', short_name(name)));
    let mut s = match text.split_once(": ") {
        Some((cost, effect)) => {
            let effect = capital(effect.strip_suffix('.').unwrap_or(effect));
            // What it costs now, when that isn't what the card says.
            match (mana_in(cost) == mana_in(&a.cost), a.cost.as_str()) {
                (true, _) => format!("{}: {}", cost, effect),
                (false, "") => format!("{}: {} (now free of mana)", cost, effect),
                (false, now) => format!("{}: {} (now {})", cost, effect, now),
            }
        }
        None if a.cost.is_empty() => text,
        None => format!("{}  {}", text, a.cost),
    };
    if named {
        s = format!("{}: {}", name, s);
    }
    s
}

/// The card a prompt is about ("Web Up: ..." -> "Web Up"), for showing it.
pub(super) fn prompt_card(prompt: &str) -> Option<&str> {
    prompt.split_once(": ").map(|(head, _)| card_only(head))
}

/// One thing that happened.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Did {
    /// This player cast this card (another player's turn has the responses to it too).
    Cast(usize, String),
    /// Played this land.
    Land(String),
    /// Attacked a player (or their planeswalker) with this many.
    Attack { at: usize, n: usize },
    /// Dealt this much damage to you, or made you lose it (total for the turn).
    HitYou(i32),
    /// One of your cards left the battlefield: its name and what became of it.
    YouLost(String, String),
    /// Another player's card did.
    Removed(String, String),
}

/// What happened in one player's turn since your last move.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct TurnRecap {
    pub(super) player: usize,
    pub(super) did: Vec<Did>,
    /// The log lines themselves, in plain words, for the full list.
    pub(super) lines: Vec<(bool, String)>,
}

/// The number after `key` in `s`.
fn number_after(s: &str, key: &str) -> Option<i32> {
    let r = &s[s.find(key)? + key.len()..];
    let end = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
    r[..end].parse().ok()
}

/// What the log says happened, by turn (`first`: whose turn it was when the lines begin).
/// Lines hold no debug lines and nothing private to a bot.
pub(super) fn recap<'a>(lines: impl Iterator<Item = &'a str>, seat: usize, first: usize) -> Vec<TurnRecap> {
    let mut out = vec![TurnRecap { player: first, ..Default::default() }];
    for raw in lines {
        let (_, l) = super::table::split_round(raw);
        // "======== P1's turn 5 ========"
        if l.contains("========") {
            if let Some((_, p, _)) = l.split_whitespace().nth(1).and_then(seat_word) {
                out.push(TurnRecap { player: p, ..Default::default() });
            }
            continue;
        }
        let t = l.trim_start();
        let Some(turn) = out.last_mut() else { continue };
        let me = format!("P{} ", seat);
        if let Some((by, name)) = super::cast_of(l) {
            if by != seat {
                // "My Precious (back face: Allure of Power)": the card's own name.
                turn.did.push(Did::Cast(by, name.split(" (").next().unwrap_or(&name).to_string()));
            }
        } else if let Some((_, r)) = t.split_once(" plays land ") {
            turn.did.push(Did::Land(r.split(" (").next().unwrap_or(r).to_string()));
        } else if t.contains(" attacks with ") {
            // Each "-> P1" (or a planeswalker's "(P1)") is one attacker.
            let mut at: Vec<(usize, usize)> = Vec::new();
            for part in t.split(" -> ").skip(1) {
                let target = part.split(' ').find_map(|w| {
                    seat_word(w.trim_end_matches(',')).map(|x| x.1)
                });
                if let Some(d) = target {
                    match at.iter_mut().find(|a| a.0 == d) {
                        Some(a) => a.1 += 1,
                        None => at.push((d, 1)),
                    }
                }
            }
            turn.did.extend(at.into_iter().map(|(at, n)| Did::Attack { at, n }));
        } else if t.starts_with(&me)
            && ["takes combat damage ", "takes damage ", "loses life "].iter().any(|k| t[me.len()..].starts_with(k))
        {
            let n = ["damage ", "loses life "].iter().find_map(|k| number_after(t, k)).unwrap_or(0);
            match turn.did.iter_mut().find_map(|d| match d {
                Did::HitYou(h) => Some(h),
                _ => None,
            }) {
                Some(h) => *h += n,
                None => turn.did.push(Did::HitYou(n)),
            }
        } else if let Some(r) = t.strip_prefix("- ") {
            // "- Gollum, Riddle Master 3/1 (P3) -> graveyard: destroyed by ..."
            let (obj, end) = match r.split_once(" -> ") {
                Some((o, e)) => (o, e.split(':').next().unwrap_or(e).trim().to_string()),
                None => match r.split_once(" ceases to exist") {
                    Some((o, _)) => (o, "gone".to_string()),
                    None => (r, "gone".to_string()),
                },
            };
            let owner = obj.rsplit(' ').next().and_then(seat_word).map(|w| w.1);
            let name = card_only(obj).to_string();
            turn.did.push(if owner == Some(seat) {
                Did::YouLost(name, end)
            } else {
                Did::Removed(name, end)
            });
        }
        // (The damage and who died say it: no line for each unblocked attacker.)
        if t.contains(" is unblocked (") || t.starts_with("commander damage to ") {
            continue;
        }
        turn.lines.push((l.starts_with("  ") || l.starts_with(" ("), tidy_line(t, seat)));
    }
    out.retain(|t| !t.lines.is_empty());
    out
}

/// A turn's casts in a few words: "cast Bolt +1", or "P2 cast Bolt" when it wasn't the
/// turn's player ("you" never appear: your own casts aren't news).
pub(super) fn casts_in_words(t: &TurnRecap) -> Option<String> {
    let mut casts = t.did.iter().filter_map(|d| match d {
        Did::Cast(by, name) => Some((*by, name.split(", ").next().unwrap_or(name))),
        _ => None,
    });
    let (by, first) = casts.next()?;
    let who = if by == t.player { String::new() } else { format!("P{} ", by) };
    let more = match casts.count() {
        0 => String::new(),
        n => format!(" +{}", n),
    };
    Some(format!("{}cast {}{}", who, first, more))
}

/// What you (or the bot for you) did, from the log: "cast Bolt and Opt, played Swamp".
pub(super) fn done_by<'a>(lines: impl Iterator<Item = &'a str>, seat: usize) -> String {
    let (mut cast, mut played) = (Vec::new(), Vec::new());
    let me = format!("P{} plays land ", seat);
    for l in lines {
        if let Some((_, name)) = super::cast_of(l).filter(|c| c.0 == seat) {
            cast.push(short_name(name.split(" (").next().unwrap_or(&name)).to_string());
        } else if let Some((_, r)) = l.split_once(&me) {
            played.push(r.split(" (").next().unwrap_or(r).to_string());
        }
    }
    let list = |verb: &str, names: Vec<String>| match names.split_last() {
        None => None,
        Some((one, [])) => Some(format!("{} {}", verb, one)),
        Some((last, rest)) => Some(format!("{} {} and {}", verb, rest.join(", "), last)),
    };
    let bits: Vec<String> = [list("played", played), list("cast", cast)].into_iter().flatten().collect();
    bits.join(", ")
}

/// One turn in a few words, without the casts (the table shows those as cards): "attacked
/// you with 2, you lost 5 life, killed your Attercop".
pub(super) fn in_words(t: &TurnRecap, seat: usize) -> String {
    let mut bits: Vec<String> = Vec::new();
    for d in &t.did {
        match d {
            // Your own attack isn't news.
            Did::Attack { .. } if t.player == seat => {}
            Did::Attack { at, n } => bits.push(if *at == seat {
                format!("attacked you with {}", n)
            } else {
                format!("attacked P{} with {}", at, n)
            }),
            Did::HitYou(n) if *n > 0 => bits.push(format!("you lost {} life", n)),
            Did::YouLost(name, end) => bits.push(format!("your {} {}", short_name(name), fate(end))),
            _ => {}
        }
    }
    bits.join(", ")
}

/// "graveyard" -> "died", "exile" -> "was exiled".
fn fate(end: &str) -> &'static str {
    match end {
        e if e.starts_with("graveyard") => "died",
        e if e.starts_with("exile") => "was exiled",
        e if e.starts_with("hand") => "went back to hand",
        e if e.starts_with("command zone") => "went to the command zone",
        e if e.starts_with("library") => "went into the library",
        _ => "is gone",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_bot_did_with_your_phase() {
        let log = [
            "R5 P0 plays land Swamp (untapped) -> 6 lands, 6 mana available",
            "R5 P0 casts HULK SMASH! (MV 2) for {1}{R} = 2, 4 mana left",
            "R5 P1 casts Opt (MV 1) for {U} = 1, 0 mana left",
            "R5 P0 casts Thanos, the Mad Titan (MV 5) for {5} = 5, 0 mana left",
        ];
        assert_eq!(done_by(log.into_iter(), 0), "played Swamp, cast HULK SMASH! and Thanos");
        assert_eq!(done_by([].into_iter(), 0), "");
    }

    #[test]
    fn log_lines_in_plain_words() {
        let t = |s: &str| tidy_line(s, 0);
        assert_eq!(
            t("P0 casts Thought Vessel (MV 2) for {2} = 2, 0 mana left"),
            "You cast Thought Vessel for {2}"
        );
        assert_eq!(
            t("P1 casts Tatyova, Benthic Druid (MV 5) from the command zone (commander cast #1, tax +0) for {3}{U}{G} = 5, 0 mana left"),
            "P1 casts Tatyova, Benthic Druid from the command zone for {3}{U}{G}"
        );
        assert_eq!(
            t("    Bilbo's Deadly Slice (P2) destroy targets The Thing 9/9 (P1) v31.1 | passed over: Thanos 6/6 (P0) v29.8"),
            "Bilbo's Deadly Slice (P2) destroy targets The Thing 9/9 (P1)"
        );
        assert_eq!(t("P3 plays land Swamp (untapped) -> 3 lands, 3 mana available"), "P3 plays Swamp");
        assert_eq!(
            t("P0 resolves Thanos, the Mad Titan: {c}{w}: put two +1/+1 counters on ~."),
            "You resolve Thanos, the Mad Titan: {C}{W}: put two +1/+1 counters on Thanos."
        );
        assert_eq!(
            t("P2 attacks with 1: Smaug 7/7 (P2) -> P0"),
            "P2 attacks with 1: Smaug 7/7 (P2) -> you"
        );
        assert_eq!(t("(P0 lets the bot play the rest of this phase)"), "(you let the bot play the rest of this phase)");
        let out = "*** P0 is ELIMINATED in round 7 (P1's turn): combat damage by P1 | life -3 poison 0 hand 7 | threat rank 4 of 4 | their permanents leave the game";
        assert_eq!(knocked_out(out), Some((0, 7, "combat damage from P1".into())));
        assert_eq!(t(out), "You are out of the game: combat damage from P1");
        assert_eq!(t(&out.replace("P0 is", "P2 is").replace("by P1", "by P0")), "P2 is out of the game: combat damage from you");
        assert_eq!(t("  P0's graveyard is exiled (3 cards)"), "Your graveyard is exiled (3 cards)");
    }

    #[test]
    fn ability_buttons_in_plain_words() {
        let mut a = ActOption {
            label: "Captain Marvel, Earth's Protector: {5}{w}{w}: put a +1/+1 counter on ~.".into(),
            cost: "{5}{W}{W}".into(),
            card: Some("Captain Marvel, Earth's Protector".into()),
            ..Default::default()
        };
        assert_eq!(action_label(&a, false), "{5}{W}{W}: Put a +1/+1 counter on Captain Marvel");
        a.cost = "{2}".into();
        assert_eq!(
            action_label(&a, true),
            "Captain Marvel, Earth's Protector: {5}{W}{W}: Put a +1/+1 counter on Captain Marvel (now {2})"
        );
        // Part of the printed cost, and nothing at all: both say what it costs now.
        a.card = Some("Serpent Specialist".into());
        a.label = "Serpent Specialist: {3}{g}: put two +1/+1 counters on ~.".into();
        let full = "{3}{G}: Put two +1/+1 counters on Serpent Specialist";
        for (now, says) in [("{3}{G}", ""), ("{3}", " (now {3})"), ("", " (now free of mana)")] {
            a.cost = now.into();
            assert_eq!(action_label(&a, false), format!("{}{}", full, says));
        }
        // No mana in it to begin with, or the same mana in another order.
        for (text, now) in [("{t}", ""), ("+1", ""), ("{0}", ""), ("{1}{u/g}, {t}, sacrifice ~", "{1}{G/U}")] {
            a.label = format!("Serpent Specialist: {}: draw a card.", text);
            a.cost = now.into();
            assert!(!action_label(&a, false).contains("now"), "{}", text);
        }
        a = ActOption { label: "Cast Opt".into(), cost: "{U}".into(), card: Some("Opt".into()), ..a };
        assert_eq!(action_label(&a, false), "Cast Opt  {U}");
    }

    #[test]
    fn prompts_in_plain_words() {
        assert_eq!(
            tidy_prompt(
                "Web Up: \"when ~ enters, exile target nonland permanent an opponent controls until ~ leaves the battlefield.\" - choose 1 target(s)",
                0
            ),
            "Web Up: When Web Up enters, exile target nonland permanent an opponent controls until Web Up leaves the battlefield. Choose a target."
        );
        assert_eq!(
            tidy_prompt("Pay for Thanos, the Mad Titan 4/4 (P0)'s ability", 0),
            "Pay for Thanos, the Mad Titan's ability"
        );
        assert_eq!(
            tidy_prompt("Bilbo, Thief in the Night 2/2 (P0): \"whenever ~ attacks, you may cast a spell. if an instant ...\" - do it?", 0),
            "Bilbo, Thief in the Night: Whenever Bilbo attacks, you may cast a spell. Do it?"
        );
        assert_eq!(prompt_card("Bilbo, Thief in the Night 2/2 (P0): x"), Some("Bilbo, Thief in the Night"));
        assert_eq!(tidy_prompt("Put 2 card(s) on the bottom of your library", 0), "Put 2 cards on the bottom of your library");
        assert_eq!(tidy_prompt("P2's hand: choose a card", 0), "P2's hand: choose a card");
    }

    #[test]
    fn a_recap_says_who_did_what_to_you() {
        let log = [
            "R6 ======== P2's turn 6 ========",
            "R6 P2 plays land Mountain (untapped) -> 6 lands, 6 mana available",
            "R6 P2 casts Bilbo's Deadly Slice (MV 3) for {1}{B}{B} = 3, 1 mana left",
            "R6   - The Thing, Ben Grimm 9/9 (P0) -> graveyard: destroyed by Bilbo's Deadly Slice (P2)",
            "R6 ======== P3's turn 6 ========",
            "R6 P3 attacks with 3: Bolg of the North 5/5 (P3) -> P0, Wolf token 2/2 (P3) -> P0, Wolf token 2/2 (P3) -> P1",
            "R6   P0 takes combat damage 5: life 38 -> 33 [combat: Bolg of the North 5/5 (P3)]",
            "R6   P0 takes combat damage 2: life 33 -> 31 [combat: Wolf token 2/2 (P3)]",
        ];
        let r = recap(log.into_iter(), 0, 0);
        assert_eq!(r.len(), 2, "the empty stretch before the first turn is left out");
        assert_eq!(
            r[0].did,
            [
                Did::Land("Mountain".into()),
                Did::Cast(2, "Bilbo's Deadly Slice".into()),
                Did::YouLost("The Thing, Ben Grimm".into(), "graveyard".into()),
            ]
        );
        assert_eq!(in_words(&r[0], 0), "your The Thing died");
        assert_eq!(in_words(&r[1], 0), "attacked you with 2, attacked P1 with 1, you lost 7 life");
        assert_eq!(casts_in_words(&r[0]).as_deref(), Some("cast Bilbo's Deadly Slice"));
    }

    #[test]
    fn a_response_on_your_turn_names_its_caster_and_your_casts_are_no_news() {
        let log = [
            "R6 ======== P0's turn 6 ========",
            "R6 P0 casts Undying Malice (MV 1) for {B} = 1, 1 mana left",
            "R6 The Mind Stone: P0 casts Sol Ring for free",
            "R6 P2 casts Bilbo's Deadly Slice (MV 3) for {1}{B}{B} = 3, 1 mana left",
        ];
        let r = recap(log.into_iter(), 0, 0);
        assert_eq!(in_words(&r[0], 0), "");
        assert_eq!(r[0].did, [Did::Cast(2, "Bilbo's Deadly Slice".into())]);
        assert_eq!(casts_in_words(&r[0]).as_deref(), Some("P2 cast Bilbo's Deadly Slice"));
    }
}
