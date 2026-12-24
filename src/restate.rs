//! Lines the reader can't take in one go, said again in words it knows. Each entry keeps the
//! printed meaning: the same instructions, one step after another, with each step's own
//! condition checked when its turn comes ("Put a quest counter on ~. Then discard a card
//! unless ~ has three or more quest counters on it").
//!
//! The first step is the ability itself; the others are resolved right after it, as part of
//! the same resolution (`When::Then`), with any targets chosen as the ability goes on the
//! stack. Only wordings of sets the simulator learned after Reality Fracture are here.

/// Between two steps of an entry of `STEPS`.
pub const STEP: char = '⟫';

/// (what a line says, how it is read): the rest of the line stays as it is. The later steps
/// start with the line's own trigger or cost.
const STEPS: &[(&str, &str)] = &[
    // Mission enchantments: the quest counter first, then what depends on them.
    (
        "put a quest counter on ~. draw a card. then discard a card unless ~ has three or more quest counters on it.",
        "put a quest counter on ~. draw a card.⟫if ~ has two or fewer quest counters on it, you discard one card.",
    ),
    (
        "put a quest counter on ~. put a +1/+1 counter on that creature. if ~ has five or more quest counters on it, instead put two +1/+1 counters on that creature.",
        "put a quest counter on ~.⟫if ~ has four or fewer quest counters on it, put a +1/+1 counter on that creature.⟫if ~ has five or more quest counters on it, put two +1/+1 counters on that creature.",
    ),
    (
        "put a quest counter on ~. create a 1/1 colorless borg artifact creature token. if ~ has six or more quest counters on it, create two of those tokens instead.",
        "put a quest counter on ~.⟫if ~ has five or fewer quest counters on it, create a 1/1 colorless borg artifact creature token.⟫if ~ has six or more quest counters on it, create two 1/1 colorless borg artifact creature tokens.",
    ),
    (
        "put a quest counter on ~. then exile cards from the top of your library until you exile a nonland card. you may play that card this turn. if ~ has five or more quest counters on it, add {r}{r}.",
        "put a quest counter on ~.⟫exile cards from the top of your library until you exile a nonland card. you may play that card this turn.⟫if ~ has five or more quest counters on it, add {r}{r}.",
    ),
    (
        "put a quest counter on ~. target opponent loses 1 life. that player loses 2 life instead if there are seven or more quest counters on ~.",
        "put a quest counter on ~.⟫target opponent loses 1 life. that player loses 2 life instead if there are seven or more quest counters on ~.",
    ),
    (
        "put a promotion counter on her. then if there are three or more promotion counters on her, remove those counters and she deals 2 damage to each opponent.",
        "put a promotion counter on ~.⟫if ~ has three or more promotion counters on it, remove those counters and she deals 2 damage to each opponent.",
    ),
    (
        "draw a card. then discard a card unless you control five or more differently named lands.",
        "draw a card.⟫if you control four or fewer differently named lands, you discard one card.",
    ),
    // (X is counted once, as the spell resolves; nothing changes the lands in between.)
    (
        "all creatures get -x/-x until end of turn, where x is the number of differently named lands you control. if x is 6 or more, create two 2/1 red klingon warrior creature tokens with haste.",
        "all creatures get -x/-x until end of turn, where x is the number of differently named lands you control.⟫if you control six or more differently named lands, create two 2/1 red klingon warrior creature tokens with haste.",
    ),
    // (Their own words, so that cards of other sets keep the reading they have.)
    ("twelve or more peace counters on it, you win the game.", "twelve or more peace counters on it, the game is yours."),
    (
        "for the first time each turn, exile the top card of your library. you may play that card this turn.",
        "for the first time each turn, exile the top card of your library. you may play it this turn.",
    ),
    // Nog, as Kellan is read ("it becomes a ... and gains ...").
    (
        "if ~ is a rogue, he becomes a ferengi scout with base power and toughness 3/4 and gains",
        "if ~ is a rogue, it becomes a ferengi scout 3/4 and gains",
    ),
    (
        "if ~ is a scout, he becomes a ferengi officer and gains",
        "if ~ is a scout, it becomes a ferengi officer and gains",
    ),
    // (A permanent spell copied: Combadge.)
    ("when you cast ~, copy it.", "when you cast ~, copy ~."),
    (
        "mill four cards. you may put a permanent card from among them into your hand. if ~ is the first spell you've cast this game, you gain 2 life.",
        "mill four cards. you may put a permanent card from among them into your hand.⟫if ~ is the first spell you've cast this game, you gain 2 life.",
    ),
    (
        "put a +1/+1 counter on ~, then add an amount of {g} equal to the number of counters on her.",
        "put a +1/+1 counter on ~.⟫add an amount of {g} equal to the number of counters on ~.",
    ),
    (
        "draw a card. if you control a whale and haven't begun an extra turn this game, take an extra turn after this one.",
        "draw a card.⟫if you control a whale and haven't begun an extra turn this game, take one extra turn after this one.",
    ),
    // ("It" is the creature itself: Tactical Officer.)
    (
        "put a +1/+1 counter on ~. untap it.",
        "put a +1/+1 counter on ~. untap ~.",
    ),
    // (Whole, as `special` plays them: "if" doesn't split them.)
    (
        "mill three cards. then return a land card from your graveyard to your hand. if you can't, create a treasure token.",
        "mill three cards. then return a land card from your graveyard to your hand. if you can't, create a treasure token.",
    ),
    (
        "assimilate a creature card exiled with it. if you can't, exile up to one target creature.",
        "assimilate a creature card exiled with it. if you can't, exile up to one target creature.",
    ),
    (
        "~ deals twice x damage to target creature. if that creature would die this turn, exile it instead.",
        "~ deals twice x damage to target creature. if that creature would die this turn, exile it instead.",
    ),
];

/// A triggered ability a card gives to others, as one of its own that watches them: the same
/// trigger, the same controller. (Hive Mind Coprocessor, Antagonist Incorporator, Combadge.)
fn granted(line: String) -> String {
    // (CR 702.44a, for a permanent that isn't a creature.)
    if line.trim_end_matches('.') == "sunburst" {
        return super::playtest::later::SUNBURST.to_string() + ".";
    }
    if let Some(rest) = line.strip_suffix(
        "choose a color. add an amount of mana of that color equal to the number of creature types among non-borg creatures you control.",
    ) {
        return format!("{rest}add x mana of any one color, where x is the number of creature types among non-borg creatures you control.");
    }
    if let Some(rest) = line.strip_prefix("when ~ enters untapped, ") {
        return format!("when ~ enters, if ~ entered untapped, {rest}");
    }
    // (Q, Stacking the Deck. What the card gains is `Game::copy_exiled`.)
    if line.starts_with("when q enters, shuffle your library, then exile cards from the top of your library until you exile a nonland card. that nonland card gains \"exile a card from your hand: create a copy of ~. you may cast the copy. activate only during your turn and only if ~ is exiled.\"") {
        return "when ~ enters, shuffle your library, then exile cards from the top of your library until you exile a nonland card. that nonland card can be copied for a card in hand.".into();
    }
    let Some(inner) = line.strip_suffix('"') else { return line };
    if let Some(rest) = inner.strip_prefix(
        "artifact creatures you control have \"whenever ~ deals combat damage to a player, ",
    ) {
        return format!("whenever an artifact creature you control deals combat damage to a player, {rest}");
    }
    if inner
        == "equipped creature has \"whenever ~ attacks while you control another creature with a communicator attached to it, ~ can't be blocked this turn."
    {
        return "whenever equipped creature attacks, if you control another creature with a communicator attached to it, equipped creature can't be blocked this turn.".into();
    }
    line
}

/// One line that is two abilities, as two lines: "when ~ enters and at the beginning of your
/// upkeep, ...".
pub fn split(line: String) -> Vec<String> {
    let line = crate::playtest::mbc::reworded(granted(line));
    if let Some(lines) = crate::playtest::mbc::split(&line) {
        return lines;
    }
    match line.strip_prefix("when ~ enters and at the beginning of your upkeep, ") {
        Some(rest) => vec![
            format!("when ~ enters, {rest}"),
            format!("at the beginning of your upkeep, {rest}"),
        ],
        None => vec![line],
    }
}

/// The steps `line` (lower case, the card's name as "~") is read as, each a whole line with
/// its trigger or cost; `None` when it is read as it is.
pub fn restate(line: &str) -> Option<Vec<String>> {
    // (An ability word or name in front says nothing: "landfall — ...".)
    let line = match line.split_once(" — ") {
        Some((label, rest)) if !label.contains([',', '.', ':']) => rest,
        _ => line,
    };
    let (from, to) = STEPS
        .iter()
        .chain(crate::playtest::mbc::STEPS)
        .find(|(from, _)| line.contains(from))?;
    let (before, after) = line.split_once(from)?;
    Some(
        to.split(STEP)
            .map(|step| format!("{before}{step}{after}"))
            .collect(),
    )
}
