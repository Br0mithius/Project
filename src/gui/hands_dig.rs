//! The Opening hands page under the league's rule: ten cards, any number of them (at least
//! three) to the bottom, back up to seven, once. Which cards go down? The most promising
//! choices by the bot's estimate, and the player's own, are played out against the next table
//! (`opening::DigAsk`) in short runs until one is clearly best or they are known to be close.

use super::hands::{GOOD, RUN_MS, WARN, count, ordinal, win_bar};
use super::{home::help, kit::panel};
use super::{CardLook, GuiApp};
use crate::playtest::Prepared;
use crate::playtest::opening::{self, DigAsk, Tally, Verdict};
use eframe::egui::{self, RichText, Ui, vec2};
use std::sync::mpsc::{Receiver, Sender};

/// The bot's choices played out, besides the player's own.
const CHOICES: usize = 5;
/// How long the games of one hand go on.
const SECS: f32 = 25.0;

/// One run: the question's number, which choices it played, and its games.
type Run = (u64, Vec<usize>, Option<Vec<Tally>>);

pub(super) struct DigState {
    /// The cards marked for the bottom (positions, lowest first).
    down: Vec<usize>,
    /// Practice: the choice was made. Own hand: the marked cards are among the choices.
    said: bool,
    /// Own hand: the next tap takes a card out.
    change: bool,
    /// The choices played out, and their games; `mine`: the player's own.
    downs: Vec<Vec<usize>>,
    games: Vec<Tally>,
    mine: Option<usize>,
    /// Practice answers so far: as good as the best, and not.
    score: (u32, u32),
    scored: bool,
    /// Counts the questions, so games of an earlier one aren't added to this one.
    no: u64,
    since: Option<web_time::Instant>,
    runs: u64,
    pending: usize,
    failed: u32,
    chan: (Sender<Run>, Receiver<Run>),
}

impl Default for DigState {
    fn default() -> Self {
        DigState {
            down: Vec::new(),
            said: false,
            change: false,
            downs: Vec::new(),
            games: Vec::new(),
            mine: None,
            score: (0, 0),
            scored: false,
            no: 0,
            since: None,
            runs: 0,
            pending: 0,
            failed: 0,
            chan: std::sync::mpsc::channel(),
        }
    }
}

impl DigState {
    /// Other cards or another seat: the games start over.
    pub(super) fn asked_anew(&mut self) {
        self.downs.clear();
        self.games.clear();
        self.mine = None;
        self.since = None;
        self.no += 1;
    }
    /// Another hand.
    pub(super) fn clear(&mut self) {
        self.down.clear();
        self.said = false;
        self.change = false;
        self.scored = false;
        self.asked_anew();
    }
    /// Marks a card for the bottom, or takes the mark off.
    fn toggle(&mut self, i: usize) {
        match self.down.binary_search(&i) {
            Ok(k) => {
                self.down.remove(k);
            }
            Err(k) => self.down.insert(k, i),
        }
    }
    /// Plays the player's choice out too: next to the same choice among the bot's, if it is
    /// there (compared by name: two Swamps are the same card).
    fn add_mine(&mut self, hand: &[String]) {
        let names = |d: &[usize]| {
            let mut v: Vec<&str> = d.iter().map(|&i| hand[i].as_str()).collect();
            v.sort_unstable();
            v
        };
        let mine = names(&self.down);
        let at = self.downs.iter().position(|d| names(d) == mine);
        self.mine = Some(at.unwrap_or_else(|| {
            self.downs.push(self.down.clone());
            self.games.push(Tally::default());
            self.downs.len() - 1
        }));
        self.since = None;
    }
    /// The best choice so far, and how the player's compares: `Keep` when the best is better.
    fn verdict(&self) -> Option<(usize, Verdict)> {
        let best = opening::leader(&self.games)?;
        let v = match self.mine {
            Some(m) if m != best => opening::verdict(&self.games[best], &self.games[m]),
            _ => Verdict::Close,
        };
        Some((best, v))
    }
    /// More games won't change the answer, or it had its time.
    fn finished(&self) -> bool {
        if self.failed >= 3 || self.since.is_some_and(|t| t.elapsed().as_secs_f32() > SECS) {
            return true;
        }
        let Some(best) = opening::leader(&self.games) else { return false };
        opening::open_choices(&self.games, self.mine)
            .iter()
            .all(|&i| i == best || opening::settled(&self.games[best], &self.games[i]))
    }
}

impl GuiApp {
    /// Takes in finished runs and starts new ones, as long as they help.
    pub(super) fn dig_poll(&mut self, ctx: &egui::Context) {
        let d = &mut self.hands.dig;
        while let Ok((no, which, played)) = d.chan.1.try_recv() {
            d.pending = d.pending.saturating_sub(1);
            let Some(played) = played else {
                d.failed += 1;
                continue;
            };
            d.failed = 0;
            if no == d.no {
                for (i, t) in which.into_iter().zip(&played) {
                    d.games[i].add(t);
                }
            }
        }
        if d.pending > 0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if !self.hands.full() || !(self.hands.lookup || self.hands.dig.said) {
            return;
        }
        if self.hands.dig.downs.is_empty() {
            let deck = Prepared::new(&self.deck, &self.db);
            let Ok(first) = deck.hand_indices(&self.hands.hand) else { return };
            let h = &mut self.hands;
            h.dig.downs = opening::promising(&deck, &self.rules, &first, CHOICES);
            h.dig.games = vec![Tally::default(); h.dig.downs.len()];
            if h.dig.said {
                h.dig.add_mine(&h.hand);
            }
        }
        if self.hands.dig.finished() {
            return;
        }
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let slots = crate::webjobs::workers().max(1);
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        let slots = crate::par::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        while self.hands.dig.pending < slots {
            let (seat, first) = (self.hands.seat, self.hands.hand.clone());
            let d = &mut self.hands.dig;
            let which = opening::open_choices(&d.games, d.mine);
            let ask = DigAsk {
                deck: self.deck.clone(),
                first,
                downs: which.iter().map(|&i| d.downs[i].clone()).collect(),
                seat,
                have: which.iter().map(|&i| d.games[i].games / slots as u32).collect(),
                run: d.runs,
                ms: RUN_MS,
            };
            d.since.get_or_insert_with(web_time::Instant::now);
            d.runs += 1;
            d.pending += 1;
            let (tx, no) = (d.chan.0.clone(), d.no);
            #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
            {
                let started = crate::webjobs::dig(&self.coll, &self.rules, ask, move |r| {
                    let _ = tx.send((no, which, r));
                });
                if !started {
                    self.hands.dig.pending = 0;
                    self.hands.dig.failed = 3;
                    return;
                }
            }
            #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
            {
                let (db, rules, table) = (self.db.clone(), self.rules.clone(), self.table.clone());
                crate::par::spawn(move || {
                    let (table, _) = opening::opponents(&table, &db, &rules);
                    let _ = tx.send((no, which, ask.play(&table, &db, &rules)));
                });
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// The ten cards, the choice, and what the simulator says about it.
    pub(super) fn dig_page(&mut self, ui: &mut Ui, names: &[String]) {
        let (lookup, said) = (self.hands.lookup, self.hands.dig.said);
        let hand_size = self.rules.dig.hand as usize;
        let least = self.hands.hand.len().saturating_sub(hand_size);
        // The answer first: under ten cards it would be off a phone's screen.
        if lookup || said {
            self.dig_answer(ui, names);
            ui.add_space(6.0);
        }
        let lands = self.hands.hand.iter().filter(|n| self.db.get(n).is_some_and(|c| c.is_land())).count();
        ui.label(
            RichText::new(format!("{}, {}", count(self.hands.hand.len(), "card"), count(lands, "land"))).strong(),
        );
        ui.label(if self.hands.dig.change {
            "Tap the card you didn't draw.".to_string()
        } else if said && !lookup {
            "The marked cards went to the bottom.".to_string()
        } else if lookup {
            format!("To compare your own choice, tap {} or more cards to put on the bottom.", least)
        } else {
            format!("Tap {} or more cards to put on the bottom. You draw back up to {}, once.", least, hand_size)
        });
        self.dig_cards(ui, !said || lookup);
        ui.add_space(6.0);
        let n = self.hands.dig.down.len();
        if !lookup && !said {
            let text = if n < least {
                format!("{} more to choose", least - n)
            } else {
                format!("Put {} down, draw {}", n, n - least)
            };
            let size = vec2(200.0, 40.0);
            let put = ui.add_enabled_ui(n >= least, |ui| super::theme::cel_button_sized(ui, &text, super::theme::Tone::Primary, 18.0, size));
            if put.inner.clicked() {
                let h = &mut self.hands;
                h.dig.said = true;
                h.to_top = true;
            }
            return;
        }
        if lookup {
            ui.horizontal_wrapped(|ui| {
                let h = &mut self.hands;
                if ui.add_enabled(n >= least && !h.dig.said, egui::Button::new("Compare my choice")).clicked() {
                    h.dig.said = true;
                    h.dig.add_mine(&h.hand);
                }
                if ui.button("Change a card").clicked() {
                    h.dig.change = !h.dig.change;
                }
                if ui.button("New game").clicked() {
                    h.clear();
                }
            });
        } else {
            let drawn: Vec<&str> = self.hands.library.iter().take(n - least).map(|s| s.as_str()).collect();
            if !drawn.is_empty() {
                ui.label(format!("This time you'd have drawn {}.", drawn.join("; ")));
            }
        }
        if lookup {
            return;
        }
        let d = &mut self.hands.dig;
        if let Some((_, v)) = d.verdict().filter(|_| !d.scored && d.pending == 0 && d.finished()) {
            d.scored = true;
            if v == Verdict::Keep {
                d.score.1 += 1;
            } else {
                d.score.0 += 1;
            }
        }
        let (good, bad) = d.score;
        ui.add_space(4.0);
        if ui.button("New hand").clicked() {
            self.deal_hand(0);
        }
        if good + bad > 0 {
            ui.label(
                RichText::new(format!(
                    "So far as good as the simulator's best: {} of {}.",
                    good,
                    count((good + bad) as usize, "hand")
                ))
                .weak(),
            );
        }
    }

    /// The cards; a tap marks one for the bottom.
    fn dig_cards(&mut self, ui: &mut Ui, open: bool) {
        let gap = 6.0;
        // Five in a row where they fit, so ten make two rows.
        let across = if ui.available_width() < 520.0 { 4.0 } else { 5.0 };
        let width = ((ui.available_width() - (across - 1.0) * gap - 2.0) / across).clamp(60.0, 130.0);
        let mut tapped = None;
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(across * (width + gap));
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for i in super::play::hand_order(&self.db, &self.hands.hand) {
                let Some(c) = self.db.get(&self.hands.hand[i]).cloned() else { continue };
                let down = self.hands.dig.down.contains(&i);
                let look = CardLook {
                    card: &c,
                    width,
                    image: None,
                    badge: down.then(|| "bottom".to_string()),
                    dimmed: down,
                    selected: false,
                };
                if self.show_card(ui, look).clicked() && open {
                    tapped = Some(i);
                }
            }
        });
        let Some(i) = tapped else { return };
        let h = &mut self.hands;
        if h.dig.change {
            h.hand.remove(i);
            h.dig.clear();
            return;
        }
        h.dig.toggle(i);
        // Another choice of one's own: ask for it again.
        h.dig.said = false;
    }

    /// The choices, best first.
    fn dig_answer(&mut self, ui: &mut Ui, names: &[String]) {
        let d = &self.hands.dig;
        let hand = &self.hands.hand;
        let seat = self.hands.seat;
        let hand_size = self.rules.dig.hand as usize;
        let (working, answer) = (!d.finished() || d.pending > 0, d.verdict());
        let cards = |v: &[usize]| {
            let order = super::play::hand_order(&self.db, hand);
            let v: Vec<&str> = order.iter().filter(|i| v.contains(i)).map(|&i| hand[i].as_str()).collect();
            if v.is_empty() { "nothing".to_string() } else { v.join("; ") }
        };
        let keeps = |i: usize| -> Vec<usize> { (0..hand.len()).filter(|k| !d.downs[i].contains(k)).collect() };
        panel(ui, "What the simulator says", |ui| {
            if d.failed >= 3 && answer.is_none() {
                ui.label(RichText::new("The games couldn't be played here. Reload the page and try again.").color(WARN));
                return;
            }
            let Some((best, v)) = answer else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let waited = d.since.map_or(0.0, |t| t.elapsed().as_secs_f32());
                    ui.label(if waited > 8.0 && d.games.iter().all(|t| t.games == 0) {
                        "Still waiting: another job may be using the simulator (see the bar below)."
                    } else {
                        "Playing the best choices out..."
                    });
                });
                return;
            };
            let kept = keeps(best);
            ui.horizontal_wrapped(|ui| {
                let color = if v == Verdict::Keep { WARN } else { GOOD };
                let text = match d.mine {
                    Some(m) if m == best => "Your choice is the best one tried".to_string(),
                    Some(m) if v != Verdict::Keep => {
                        if opening::settled(&d.games[best], &d.games[m]) {
                            "Your choice is about as good as the best".to_string()
                        } else {
                            "Your choice is too close to the best to tell apart".to_string()
                        }
                    }
                    _ if kept.len() == hand_size => format!("Keep {}, draw none", kept.len()),
                    _ => format!("Keep {}, draw {}", kept.len(), hand_size - kept.len()),
                };
                ui.label(RichText::new(text).size(22.0).strong().color(color));
                if working {
                    ui.spinner();
                }
            });
            if let Some(m) = d.mine.filter(|_| v == Verdict::Keep) {
                let (gap, se) = opening::gap(&d.games[best], &d.games[m]);
                ui.label(format!(
                    "That is better than your choice by {:.0} points of win chance (± {:.0}).",
                    100.0 * gap,
                    (196.0 * se).max(1.0)
                ));
            }
            ui.label(format!("Keep: {}.", cards(&kept)));
            ui.label(format!("Bottom: {}.", cards(&d.downs[best])));
            let close = opening::open_choices(&d.games, None).len();
            if close > 1 && !working {
                ui.label(format!("The best {} are too close to tell apart.", close));
            }
            ui.add_space(6.0);
            let mut order: Vec<usize> = (0..d.downs.len()).filter(|&i| d.games[i].games > 0).collect();
            order.sort_by(|&a, &b| d.games[b].rate().total_cmp(&d.games[a].rate()).then(a.cmp(&b)));
            for i in order {
                let k = keeps(i);
                let title = match (d.mine == Some(i), i == best) {
                    (true, _) => format!("Yours, keep {}", k.len()),
                    (_, true) => format!("Best, keep {}", k.len()),
                    _ => format!("Keep {}", k.len()),
                };
                win_bar(ui, &title, &d.games[i]);
                if i != best {
                    ui.label(RichText::new(difference(hand, &d.downs[best], &d.downs[i])).weak());
                }
                ui.add_space(4.0);
            }
            let against = if names.is_empty() {
                "strong sample decks (tick your next table under League to use theirs)".to_string()
            } else {
                names.join(", ")
            };
            help(
                ui,
                &format!(
                    "{} games against {}{}.",
                    d.games.iter().map(|t| t.games).sum::<u32>(),
                    against,
                    if working { ", still playing" } else { "" }
                ),
                &format!(
                    "Each choice starts with these ten cards, puts its cards on the bottom, draws back up to {} from a new shuffle, and is played to the end with the bots in every seat, {}. The choices tried are the most promising ones by the bot's quick estimate{}. An even four-player game is 25%. People don't play like the bots, so trust a clear gap more than a small one. The best of several choices also looks a little better than it is, since luck helped pick it.",
                    hand_size,
                    match seat {
                        Some(s) => format!("you going {}", ordinal(s)),
                        None => "you going first, second, third and fourth equally often".into(),
                    },
                    if d.mine.is_some() { ", and yours" } else { "" }
                ),
            );
        });
        if working {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

/// How a choice differs from the best one: "keeps Swamp, not Sol Ring".
fn difference(hand: &[String], best: &[usize], other: &[usize]) -> String {
    // (By name: which of two alike cards goes down makes no difference.)
    let less = |a: &[usize], b: &[usize]| {
        let mut left: Vec<&str> = b.iter().map(|&i| hand[i].as_str()).collect();
        let mut out = Vec::new();
        for &i in a {
            match left.iter().position(|n| *n == hand[i]) {
                Some(k) => {
                    left.swap_remove(k);
                }
                None => out.push(hand[i].as_str()),
            }
        }
        out.join("; ")
    };
    match (less(best, other), less(other, best)) {
        (k, b) if !k.is_empty() && !b.is_empty() => format!("Also keeps {}. Bottoms {}.", k, b),
        (k, _) if !k.is_empty() => format!("Also keeps {}.", k),
        (_, b) => format!("Also bottoms {}.", b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand() -> Vec<String> {
        ["Swamp", "Swamp", "Island", "Sol Ring", "Bear", "Ogre", "Giant", "Bolt", "Duress", "Wurm"]
            .map(String::from)
            .to_vec()
    }

    /// The player's choice counts as the bot's when it is the same cards by name, and is played
    /// out next to them otherwise.
    #[test]
    fn my_choice_joins_the_choices_once() {
        let hand = hand();
        let start = |down: Vec<usize>| {
            let mut d = DigState { downs: vec![vec![0, 8, 9], vec![7, 8, 9]], down, ..Default::default() };
            d.games = vec![Tally::default(); 2];
            d.add_mine(&hand);
            (d.mine, d.downs.len(), d.games.len())
        };
        assert_eq!(start(vec![1, 8, 9]), (Some(0), 2, 2));
        assert_eq!(start(vec![6, 7, 8, 9]), (Some(2), 3, 3));
    }

    #[test]
    fn taps_mark_and_unmark() {
        let mut d = DigState::default();
        for i in [5, 2, 9, 5] {
            d.toggle(i);
        }
        assert_eq!(d.down, vec![2, 9]);
    }

    /// The answer waits for the player's own choice, and says whether it is clearly worse.
    #[test]
    fn the_answer_weighs_the_players_choice() {
        let t = |wins, games| Tally { wins, games, ..Default::default() };
        let mut d = DigState { games: vec![t(500, 1000), t(300, 1000), t(20, 50)], mine: Some(2), ..Default::default() };
        assert!(!d.finished(), "too few games of the player's choice");
        d.games[2] = t(380, 1000);
        assert_eq!(d.verdict(), Some((0, Verdict::Keep)));
        assert!(d.finished());
        d.games[2] = t(490, 1000);
        assert_eq!(d.verdict(), Some((0, Verdict::Close)));
        assert!(!d.finished(), "could still be a real difference");
        d.games = vec![t(5000, 10_000), t(3000, 10_000), t(4950, 10_000)];
        assert!(d.finished());
    }

    #[test]
    fn differences_are_named() {
        let h = hand();
        assert_eq!(difference(&h, &[0, 8, 9], &[1, 7, 8, 9]), "Also bottoms Bolt.");
        assert_eq!(difference(&h, &[0, 8, 9], &[7, 8, 9]), "Also keeps Swamp. Bottoms Bolt.");
    }
}
