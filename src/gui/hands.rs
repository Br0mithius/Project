//! Opening hands: is this hand a keep? Practice with hands dealt from the open deck, or tap in
//! the cards really drawn. Every hand is played out by the simulator against the next
//! table and compared with what a mulligan is worth (`playtest::opening`). The games come in
//! runs of about a second on the web workers (threads on the desktop), so the answer shows
//! early and firms up while it is on screen; what a mulligan is worth is kept between hands.
//! Under the league's own rule (ten cards, any number to the bottom, back up to seven) the
//! question is which cards to put down: `hands_dig`.

use super::home::{card as panel, help};
use super::{Action, CardLook, GuiApp, columns_or_stack, page_title, scroll_row};
use crate::analysis;
use crate::playtest::Prepared;
use crate::playtest::opening::{self, Ask, Tally, Verdict};
use eframe::egui::{self, Color32, RichText, Ui, vec2};
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{Receiver, Sender};

pub(super) const GOOD: Color32 = Color32::from_rgb(130, 220, 140);
pub(super) const WARN: Color32 = Color32::from_rgb(255, 190, 110);
const BAD: Color32 = Color32::from_rgb(255, 120, 100);

/// How long one run of games takes, and the runs a hand gets before its answer stands.
pub(super) const RUN_MS: u32 = 800;
const HAND_SECS: f32 = 15.0;
/// Games played ahead to learn a mulligan's worth, while no hand is waiting.
const AHEAD: u32 = 1500;

type Played = Option<(Tally, Tally)>;

pub(super) struct HandsState {
    pub(super) lookup: bool,
    /// The deck and rules everything below was played with, the opponents with every card of
    /// theirs, and a count of the changes (runs from before one are dropped).
    key: String,
    table: crate::table::Table,
    version: u64,
    /// The cards to ask about: seven, or ten under the league's rule.
    pub(super) size: usize,
    /// Those cards, or fewer while they are being tapped in; the rest of a practice library.
    pub(super) hand: Vec<String>,
    pub(super) library: Vec<String>,
    /// Mulligans taken before this hand, and our place in the turn order.
    taken: u8,
    pub(super) seat: Option<usize>,
    /// Practice: what the player said (keep?).
    said: Option<bool>,
    /// Practice answers so far: matching the simulator, not matching, close calls.
    score: (u32, u32, u32),
    scored: bool,
    /// Cards drawn after keeping.
    drawn: usize,
    keep: Tally,
    /// What a mulligan is worth, by mulligans taken and seat.
    mull: HashMap<(u8, Option<usize>), Tally>,
    /// The bot's own answer and the cards it would put on the bottom.
    bot: Option<(bool, Vec<String>)>,
    /// Counts the hands looked at, so games of an earlier hand aren't added to this one.
    hand_no: u64,
    /// When this hand's games began.
    since: Option<web_time::Instant>,
    runs: u64,
    pending: usize,
    /// The league's opening draw: what goes to the bottom.
    pub(super) dig: super::hands_dig::DigState,
    /// Show the page from its top next time (another hand to look at).
    pub(super) to_top: bool,
    /// Runs that couldn't be played; after a few the page stops trying.
    failed: u32,
    #[allow(clippy::type_complexity)]
    chan: (Sender<(u64, u64, Ask, Played)>, Receiver<(u64, u64, Ask, Played)>),
}

impl Default for HandsState {
    fn default() -> Self {
        HandsState {
            lookup: false,
            key: String::new(),
            table: Default::default(),
            version: 0,
            size: 7,
            hand: Vec::new(),
            library: Vec::new(),
            taken: 0,
            seat: None,
            said: None,
            score: (0, 0, 0),
            scored: false,
            drawn: 0,
            keep: Tally::default(),
            mull: HashMap::new(),
            bot: None,
            hand_no: 0,
            since: None,
            runs: 0,
            pending: 0,
            dig: Default::default(),
            to_top: false,
            failed: 0,
            chan: std::sync::mpsc::channel(),
        }
    }
}

impl HandsState {
    pub(super) fn full(&self) -> bool {
        self.hand.len() - self.drawn == self.size
    }
    fn mulligan(&self) -> Tally {
        self.mull.get(&(self.taken, self.seat)).copied().unwrap_or_default()
    }
    /// The question changed (other cards, mulligans taken or seat): its games start over.
    pub(super) fn asked_anew(&mut self) {
        self.keep = Tally::default();
        self.bot = None;
        self.hand_no += 1;
        self.since = None;
        self.dig.asked_anew();
    }
    /// Another deck, set of rules or opponent's card: everything is measured again.
    fn played_with(&mut self, key: String, table: &crate::table::Table) {
        if self.key == key && self.table == *table {
            return;
        }
        self.key = key;
        self.table = table.clone();
        self.version += 1;
        self.mull.clear();
        self.failed = 0;
        self.score = (0, 0, 0);
        self.taken = 0;
        self.dig = Default::default();
        self.clear();
    }
    pub(super) fn clear(&mut self) {
        // (Not in `asked_anew`: the same hand counts once, whatever seat it is asked for.)
        self.scored = false;
        self.hand.clear();
        self.library.clear();
        self.said = None;
        self.drawn = 0;
        self.dig.clear();
        self.asked_anew();
    }
    /// This hand has had its games.
    fn finished(&self) -> bool {
        opening::settled(&self.keep, &self.mulligan())
            || self.since.is_some_and(|t| t.elapsed().as_secs_f32() > HAND_SECS)
    }
}

/// How likely the better-looking side really is better, in words.
fn sureness(keep: &Tally, mull: &Tally) -> String {
    let (d, se) = opening::gap(keep, mull);
    // The normal distribution's cumulative share (logistic approximation, within 1 point).
    let p = 100.0 / (1.0 + (-1.702 * (d.abs() / se.max(1e-4))).exp());
    if p >= 99.0 { "over 99% sure".into() } else { format!("{:.0}% sure", p) }
}

pub(super) fn ordinal(n: usize) -> &'static str {
    ["first", "second", "third", "fourth"][n.min(3)]
}

impl GuiApp {
    /// Takes in finished runs and starts new ones, as long as they help.
    fn hands_poll(&mut self, ctx: &egui::Context) {
        while let Ok((version, no, ask, played)) = self.hands.chan.1.try_recv() {
            let h = &mut self.hands;
            h.pending = h.pending.saturating_sub(1);
            let Some((k, m)) = played else {
                h.failed += 1;
                continue;
            };
            h.failed = 0;
            if version != h.version {
                continue;
            }
            h.mull.entry((ask.taken, ask.seat)).or_default().add(&m);
            if no == h.hand_no {
                h.keep.add(&k);
            }
        }
        if self.hands.pending > 0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let h = &self.hands;
        let ask_hand = h.full() && h.taken < opening::MAX_TAKEN;
        let more = if ask_hand { !h.finished() } else { h.mulligan().games < AHEAD };
        if !more || h.failed >= 3 || h.taken >= opening::MAX_TAKEN {
            return;
        }
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let slots = crate::webjobs::workers().max(1);
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        let slots = crate::par::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        while self.hands.pending < slots {
            let h = &mut self.hands;
            let n = slots as u32;
            let ask = Ask {
                deck: self.deck.clone(),
                hand: ask_hand.then(|| h.hand[..7].to_vec()),
                taken: h.taken,
                seat: h.seat,
                have: (h.keep.games / n, h.mulligan().games / n),
                run: h.runs,
                ms: RUN_MS,
            };
            if ask_hand && h.since.is_none() {
                h.since = Some(web_time::Instant::now());
            }
            h.runs += 1;
            h.pending += 1;
            let (tx, version, no) = (h.chan.0.clone(), h.version, h.hand_no);
            #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
            {
                let a = ask.clone();
                let started = crate::webjobs::opening(&self.coll, &self.rules, ask, move |r| {
                    let _ = tx.send((version, no, a, r));
                });
                if !started {
                    self.hands.pending = 0;
                    self.hands.failed = 3;
                    return;
                }
            }
            #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
            {
                let (db, rules, table) = (self.db.clone(), self.rules.clone(), self.table.clone());
                crate::par::spawn(move || {
                    let (table, _) = opening::opponents(&table, &db, &rules);
                    let r = ask.play(&table, &db, &rules);
                    let _ = tx.send((version, no, ask, r));
                });
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// New cards; `taken`: mulligans before them.
    pub(super) fn deal_hand(&mut self, taken: u8) {
        let mut lib: Vec<String> = analysis::library(&self.deck, &self.db)
            .iter()
            .map(|c| c.name.clone())
            .collect();
        analysis::Rng::seeded().shuffle(&mut lib);
        let h = &mut self.hands;
        h.clear();
        h.hand = lib.drain(..h.size.min(lib.len())).collect();
        h.library = lib;
        h.taken = taken;
        h.to_top = true;
    }

    pub(super) fn hands_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        page_title(ui, "Opening hands");
        let cards = analysis::library(&self.deck, &self.db).len();
        if self.deck.commander.is_none() || cards < 20 {
            ui.label("Open or build a deck first: hands are dealt from it.");
            if ui.button("Go to the Builder").clicked() {
                self.tab = super::Tab::Build;
            }
            return;
        }
        let names = self.table.next_names(&self.db);
        let league = self.rules.opening == crate::db::OpeningRule::League;
        let key = format!("{} {} {}", self.rev, league, self.deck.to_text());
        self.hands.played_with(key, &self.table);
        self.hands.size = if league { self.rules.dig.draw as usize } else { 7 };
        if !self.hands.lookup && self.hands.hand.is_empty() {
            self.deal_hand(0);
        }
        if league {
            self.dig_poll(ui.ctx());
        } else {
            self.hands_poll(ui.ctx());
        }
        self.hands_mode(ui);
        if self.hands.lookup && !self.hands.full() {
            self.hands_picked(ui);
        }
        let mut area = egui::ScrollArea::vertical()
            .id_salt("hands_scroll")
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.hands.to_top) {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                self.hands_top(ui, league);
                ui.add_space(6.0);
                if league {
                    if !self.hands.lookup || self.hands.full() {
                        self.dig_page(ui, &names);
                    } else {
                        self.hands_picker(ui);
                    }
                    ui.add_space(12.0);
                    self.hands_odds(ui, acts);
                    return;
                }
                if !self.hands.lookup || self.hands.full() {
                    self.hands_cards(ui, acts);
                    ui.add_space(6.0);
                }
                if self.hands.lookup {
                    if self.hands.full() {
                        self.hands_answer(ui, &names);
                    } else {
                        self.hands_picker(ui);
                    }
                } else {
                    self.hands_practice(ui, &names);
                }
                ui.add_space(12.0);
                self.hands_odds(ui, acts);
            });
    }

    /// Practice or lookup.
    fn hands_mode(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (lookup, name) in [(false, "Practice"), (true, "My real hand")] {
                if ui.selectable_label(self.hands.lookup == lookup, name).clicked()
                    && self.hands.lookup != lookup
                {
                    self.hands.lookup = lookup;
                    self.hands.taken = 0;
                    self.hands.clear();
                }
            }
        });
    }

    /// The turn order and the mulligans taken.
    fn hands_top(&mut self, ui: &mut Ui, league: bool) {
        scroll_row(ui, "hands_seat", |ui| {
            ui.label("You go");
            for (seat, name) in [
                (None, "any"),
                (Some(0), "1st"),
                (Some(1), "2nd"),
                (Some(2), "3rd"),
                (Some(3), "4th"),
            ] {
                if seat.is_some_and(|s| s >= self.rules.players.clamp(2, 4) as usize) {
                    continue;
                }
                if ui.selectable_label(self.hands.seat == seat, name).clicked()
                    && self.hands.seat != seat
                {
                    self.hands.seat = seat;
                    self.hands.asked_anew();
                }
            }
        });
        if self.hands.lookup && !league {
            scroll_row(ui, "hands_taken", |ui| {
                ui.label("Mulligans taken");
                for n in 0..opening::MAX_TAKEN {
                    if ui.selectable_label(self.hands.taken == n, n.to_string()).clicked()
                        && self.hands.taken != n
                    {
                        self.hands.taken = n;
                        self.hands.asked_anew();
                    }
                }
            });
        }
    }

    /// The hand, as cards.
    fn hands_cards(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let h = &self.hands;
        if h.hand.is_empty() {
            return;
        }
        let lands = h
            .hand
            .iter()
            .filter(|n| self.db.get(n).is_some_and(|c| c.is_land()))
            .count();
        let mut line = if h.lookup {
            format!("{}. Tap a card to take it out.", count(lands, "land"))
        } else {
            format!("{}, {}", count(h.hand.len(), "card"), count(lands, "land"))
        };
        if !h.lookup && h.taken > 0 {
            line += &format!(" · hand number {}", h.taken + 1);
        }
        ui.label(RichText::new(line).strong());
        let gap = 6.0;
        let width = ((ui.available_width() - 3.0 * gap - 2.0) / 4.0).clamp(60.0, 140.0);
        let mut out = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            // Lands together, then spells by cost, as in a game.
            for i in super::play::hand_order(&self.db, &self.hands.hand) {
                let Some(c) = self.db.get(&self.hands.hand[i]).cloned() else { continue };
                let look = CardLook {
                    card: &c,
                    width,
                    image: None,
                    badge: None,
                    dimmed: false,
                    selected: false,
                };
                if self.show_card(ui, look).clicked() {
                    if self.hands.lookup {
                        out = Some(i);
                    } else {
                        acts.push(Action::Select(c.name.clone()));
                    }
                }
            }
        });
        if let Some(i) = out {
            self.hands.hand.remove(i);
            self.hands.asked_anew();
        }
    }

    /// Lookup: the cards tapped in so far, on one row that stays in view above the list.
    fn hands_picked(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new(match self.hands.hand.len() {
                0 if self.hands.size == 10 => "Tap the ten cards you drew.".to_string(),
                0 => "Tap the seven cards you drew.".to_string(),
                n => format!("{} to go. Tap one here to take it out:", self.hands.size - n),
            })
            .strong(),
        );
        let mut out = None;
        scroll_row(ui, "hands_picked", |ui| {
            if self.hands.hand.is_empty() {
                // Keeps the row's height, so the first tap doesn't move the list.
                ui.add_visible(false, egui::Button::new(" "));
            }
            for (i, n) in self.hands.hand.iter().enumerate() {
                if ui.button(RichText::new(n).color(GOOD)).clicked() {
                    out = Some(i);
                }
            }
        });
        if let Some(i) = out {
            self.hands.hand.remove(i);
            self.hands.asked_anew();
        }
    }

    /// Lookup: the deck's cards to tap in, lands first. Nothing moves as they are tapped, so
    /// the next tap lands where it was aimed.
    fn hands_picker(&mut self, ui: &mut Ui) {
        // Copies of each card, and how many of them aren't picked yet.
        let mut left: BTreeMap<(bool, u32, String), (usize, usize)> = BTreeMap::new();
        for c in analysis::library(&self.deck, &self.db) {
            let key = (!c.is_land(), if c.is_land() { 0 } else { c.mana_value() as u32 }, c.name.clone());
            left.entry(key).or_insert((0, 0)).0 += 1;
        }
        for (key, (all, n)) in left.iter_mut() {
            *n = all.saturating_sub(self.hands.hand.iter().filter(|x| **x == key.2).count());
        }
        let mut add = None;
        for (spells, title) in [(false, "Lands"), (true, "Spells, cheapest first")] {
            ui.add_space(4.0);
            ui.label(RichText::new(title).strong());
            ui.horizontal_wrapped(|ui| {
                for ((_, _, name), (all, n)) in left.iter().filter(|(k, _)| k.0 == spells) {
                    let text = if *all > 1 { format!("{} x{}", name, n) } else { name.clone() };
                    let b = egui::Button::new(text).wrap_mode(egui::TextWrapMode::Extend);
                    if ui.add_enabled(*n > 0, b).clicked() {
                        add = Some(name.clone());
                    }
                }
            });
        }
        if let Some(name) = add {
            self.hands.hand.push(name);
            self.hands.to_top = self.hands.full();
            self.hands.asked_anew();
        }
    }

    /// Practice: the question, then the simulator's answer.
    fn hands_practice(&mut self, ui: &mut Ui, names: &[String]) {
        let taken = self.hands.taken;
        let Some(said) = self.hands.said else {
            ui.label(match taken {
                0 => "Your first mulligan is free: you'd draw seven new cards and keep all seven.".to_string(),
                n => format!(
                    "You've taken {}. Another one means keeping {} cards.",
                    count(n as usize, "mulligan"),
                    7 - opening::to_bottom(n + 1)
                ),
            });
            ui.horizontal(|ui| {
                for (keep, name) in [(true, "Keep"), (false, "Mulligan")] {
                    let b = egui::Button::new(RichText::new(name).size(16.0)).min_size(vec2(120.0, 40.0));
                    if ui.add(b).clicked() {
                        self.hands.said = Some(keep);
                    }
                }
            });
            return;
        };
        self.hands_answer(ui, names);
        // Count the answer once, when the games are in.
        let v = opening::verdict(&self.hands.keep, &self.hands.mulligan());
        if !self.hands.scored && self.hands.finished() && self.hands.pending == 0 && v != Verdict::Unknown {
            self.hands.scored = true;
            match v {
                Verdict::Keep if said => self.hands.score.0 += 1,
                Verdict::Mulligan if !said => self.hands.score.0 += 1,
                Verdict::Close => self.hands.score.2 += 1,
                _ => self.hands.score.1 += 1,
            }
        }
        let mut deal = None;
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("New hand").clicked() {
                deal = Some(0);
            }
            if !said && taken + 1 < opening::MAX_TAKEN && ui.button("Draw the next seven").clicked() {
                deal = Some(taken + 1);
            }
            if said && !self.hands.library.is_empty() && ui.button("Draw a card").clicked() {
                let c = self.hands.library.remove(0);
                self.hands.hand.push(c);
                self.hands.drawn += 1;
            }
        });
        let (right, wrong, close) = self.hands.score;
        if right + wrong + close > 0 {
            ui.label(
                RichText::new(format!(
                    "So far you agree with the simulator on {} of {} clear hands, with {}.",
                    right,
                    right + wrong,
                    count(close as usize, "close call")
                ))
                .weak(),
            );
        }
        if let Some(t) = deal {
            self.deal_hand(t);
        }
    }

    /// What the simulator says about the hand.
    fn hands_answer(&mut self, ui: &mut Ui, names: &[String]) {
        if self.hands.bot.is_none() {
            let deck = Prepared::new(&self.deck, &self.db);
            if let Ok(hand) = deck.hand_indices(&self.hands.hand[..7]) {
                self.hands.bot = Some(opening::bot_view(&deck, &self.rules, &hand, self.hands.taken));
            }
        }
        let (keep, mull) = (self.hands.keep, self.hands.mulligan());
        let v = opening::verdict(&keep, &mull);
        let working = !self.hands.finished() || self.hands.pending > 0;
        let (failed, waited) = (
            self.hands.failed >= 3,
            self.hands.since.map_or(0.0, |t| t.elapsed().as_secs_f32()),
        );
        let (said, taken, seat) = (self.hands.said, self.hands.taken, self.hands.seat);
        let bot = self.hands.bot.clone();
        panel(ui, "What the simulator says", |ui| {
            if failed && v == Verdict::Unknown {
                ui.label(RichText::new("The games couldn't be played here. Reload the page and try again.").color(WARN));
                return;
            }
            let (d, se) = opening::gap(&keep, &mull);
            match v {
                Verdict::Unknown => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(if waited > 8.0 && keep.games == 0 {
                            "Still waiting: another job may be using the simulator (see the bar below)."
                        } else {
                            "Playing this hand out..."
                        });
                    });
                    // The first games, while the rest come in.
                    if keep.games.min(mull.games) >= 20 {
                        win_bar(ui, "Keep this hand", &keep);
                        win_bar(ui, "Take a mulligan", &mull);
                    }
                    return;
                }
                // Not clear yet, and more games are coming.
                Verdict::Close if working && !opening::settled(&keep, &mull) => {
                    let side = if d >= 0.0 { "Leaning keep" } else { "Leaning mulligan" };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(side).size(24.0).strong().color(WARN));
                        ui.spinner();
                    });
                    ui.label(format!("{}, playing more games to be sure.", capital(&sureness(&keep, &mull))));
                }
                Verdict::Close => {
                    ui.label(RichText::new("Close call").size(24.0).strong().color(WARN));
                    ui.label(format!(
                        "{} {} looks {:.0} points better (± {:.0}).",
                        if opening::settled(&keep, &mull) {
                            "Either choice is fine."
                        } else {
                            "The games can't tell the two apart."
                        },
                        if d >= 0.0 { "Keeping" } else { "A mulligan" },
                        100.0 * d.abs(),
                        (196.0 * se).max(1.0)
                    ));
                }
                Verdict::Keep | Verdict::Mulligan => {
                    let (word, color) = if v == Verdict::Keep { ("Keep", GOOD) } else { ("Mulligan", BAD) };
                    ui.label(RichText::new(word).size(24.0).strong().color(color));
                    ui.label(format!(
                        "{} that {} is better, by {:.0} points of win chance (± {:.0}).",
                        capital(&sureness(&keep, &mull)),
                        if v == Verdict::Keep { "keeping" } else { "a mulligan" },
                        100.0 * d.abs(),
                        (196.0 * se).max(1.0)
                    ));
                }
            }
            if let Some(said) = said.filter(|_| v != Verdict::Close || !working) {
                let word = if said { "keep" } else { "mulligan" };
                let (text, color) = match v {
                    Verdict::Close => (format!("You said {}: fine.", word), GOOD),
                    _ if (v == Verdict::Keep) == said => (format!("You said {}: the simulator agrees.", word), GOOD),
                    _ => (format!("You said {}: the simulator disagrees.", word), WARN),
                };
                ui.label(RichText::new(text).color(color));
            }
            ui.add_space(6.0);
            for (name, t) in [("Keep this hand", &keep), ("Take a mulligan", &mull)] {
                win_bar(ui, name, t);
            }
            let why = opening::reason(&keep, &mull, v);
            if !why.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("Why").strong());
                ui.label(why);
            }
            if let Some((bot_keeps, down)) = &bot {
                if !down.is_empty() {
                    ui.label(format!("If you keep, put {} on the bottom (the bot's pick, used in these games).", down.join(" and ")));
                }
                ui.label(
                    RichText::new(format!(
                        "The bot's quick rule, by lands and cheap plays, says {}.",
                        if *bot_keeps { "keep" } else { "mulligan" }
                    ))
                    .weak(),
                );
            }
            ui.add_space(4.0);
            let against = if names.is_empty() {
                "strong sample decks (tick your next table under League to use theirs)".to_string()
            } else {
                names.join(", ")
            };
            help(
                ui,
                &format!(
                    "{} games against {}{}.",
                    keep.games + mull.games,
                    against,
                    if working { ", still playing" } else { "" }
                ),
                &format!(
                    "Each game is played to the end with the bots in every seat, {}. Keeping starts with exactly these cards. A mulligan is the average over new hands under the London rule, {}. An even four-player game is 25%. People don't play like the bots, so trust a clear answer more than a small difference.",
                    match seat {
                        Some(s) => format!("you going {}", ordinal(s)),
                        None => "you going first, second, third and fourth equally often".into(),
                    },
                    match opening::to_bottom(taken + 1) {
                        0 => "with this first mulligan free".to_string(),
                        n => format!("with {} to the bottom", count(n, "card")),
                    }
                ),
            );
        });
        if working {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.hands.lookup {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if self.hands.taken + 1 < opening::MAX_TAKEN && ui.button("I took the mulligan").clicked() {
                    self.hands.taken += 1;
                    self.hands.clear();
                }
                if ui.button("New game").clicked() {
                    self.hands.taken = 0;
                    self.hands.clear();
                }
            });
        }
    }

    /// Land odds over many opening hands (no games played).
    fn hands_odds(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        egui::CollapsingHeader::new(RichText::new("Land odds for this deck").strong())
            .default_open(false)
            .show(ui, |ui| {
                if ui.button("Deal 20,000 opening hands").clicked() {
                    acts.push(Action::Simulate);
                }
                let Some(r) = &self.sim else { return };
                columns_or_stack(ui, 2, |col, ui| {
                    if col == 0 {
                        ui.label(RichText::new("Lands in opening hand").strong());
                        for (k, n) in r.land_hist.iter().enumerate().filter(|x| *x.1 > 0) {
                            let p = *n as f32 / r.trials as f32;
                            ui.horizontal(|ui| {
                                ui.label(format!("{} lands", k));
                                ui.add(
                                    egui::ProgressBar::new(p)
                                        .desired_width(220.0)
                                        .text(format!("{:.0}%", p * 100.0)),
                                );
                            });
                        }
                        ui.label(
                            RichText::new(format!("Two to five lands: {:.0}%", r.keepable * 100.0)).strong(),
                        );
                        return;
                    }
                    ui.label(RichText::new("Hitting land drops (on the play)").strong());
                    for (k, p) in r.land_drops.iter().enumerate() {
                        ui.label(format!("{} lands by turn {}: {:.0}%", k + 1, k + 1, p * 100.0));
                    }
                    if let Some((mv, p)) = r.commander_on_curve {
                        ui.label(
                            RichText::new(format!("Commander castable on turn {}: {:.0}%", mv, p * 100.0)).strong(),
                        );
                    }
                });
            });
    }
}

/// "1 land", "3 lands".
pub(super) fn count(n: usize, what: &str) -> String {
    format!("{} {}{}", n, what, if n == 1 { "" } else { "s" })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// A win chance as a bar, with the range it is likely in as a pale band around its end.
pub(super) fn win_bar(ui: &mut Ui, name: &str, t: &Tally) {
    ui.label(format!(
        "{}: wins {:.0}% (± {:.0})",
        name,
        100.0 * t.rate(),
        (196.0 * t.se()).max(1.0)
    ));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 10.0), egui::Sense::hover());
    let at = |p: f32| rect.left() + rect.width() * p.clamp(0.0, 1.0);
    let part = |a: f32, b: f32| egui::Rect::from_x_y_ranges(at(a)..=at(b), rect.y_range());
    let p = ui.painter();
    p.rect_filled(rect, 3.0, Color32::from_rgb(52, 54, 64));
    p.rect_filled(part(0.0, t.rate()), 3.0, Color32::from_rgb(110, 160, 230));
    let e = 1.96 * t.se();
    p.rect_filled(part(t.rate() - e, t.rate() + e), 0.0, Color32::from_white_alpha(70));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::{Table, TradePick};

    fn asked() -> (HandsState, Table) {
        let mut t = Table::default();
        t.picks.insert("Will".into(), vec![TradePick { card: "Bolt Bend".into(), ..Default::default() }]);
        let mut h = HandsState::default();
        h.played_with("deck".into(), &t);
        h.hand = vec!["Swamp".into(); 7];
        h.keep = Tally { games: 300, wins: 100, ..Default::default() };
        h.mull.insert((0, None), h.keep);
        (h, t)
    }

    /// Changing an opponent's cards (their trade picks, or cards they were seen playing) drops
    /// every result and the runs under way; the same table keeps them.
    #[test]
    fn an_opponents_changed_cards_start_the_games_over() {
        let (mut h, mut t) = asked();
        let version = h.version;
        h.played_with("deck".into(), &t);
        assert_eq!((h.keep.games, h.mulligan().games, h.version), (300, 300, version));
        t.picks.clear();
        h.played_with("deck".into(), &t);
        assert_eq!((h.keep.games, h.mulligan().games), (0, 0));
        assert!(h.hand.is_empty() && h.version != version);
        let version = h.version;
        t.seen.insert("will".into(), vec!["Chaos Warp".into()]);
        h.played_with("deck".into(), &t);
        assert_ne!(h.version, version);
    }

    /// Asking about the same hand from another seat plays it again but doesn't count it twice.
    #[test]
    fn a_hand_counts_once_whatever_the_seat() {
        let (mut h, _) = asked();
        h.scored = true;
        h.seat = Some(2);
        h.asked_anew();
        assert!(h.scored && h.keep.games == 0);
        h.clear();
        assert!(!h.scored);
    }
}
