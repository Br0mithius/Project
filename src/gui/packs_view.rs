//! Deck > Packs & synergy: how the open deck's cards work together (`crate::synergy`, read
//! from their text) and the card packs that won more games in tests (`crate::theme_packs`).
//! Only the packs carry win rates: a reading never shows one, and a pack without a confirmed
//! gain says so.

use super::home::{card as panel, help};
use super::{Action, GuiApp, Tab, columns_or_stack, page_title};
use crate::archetypes::ARCHETYPES;
use crate::synergy::{self, Group, Near, Wipe};
use crate::theme_packs::{self, Change, Have, Kind, Pack, Row};
use eframe::egui::{self, Color32, RichText, Ui};

const GOOD: Color32 = Color32::from_rgb(130, 220, 140);
const WARN: Color32 = Color32::from_rgb(255, 190, 110);

/// Groups shown before "Show all".
const FIRST: usize = 6;
/// Cards named for a theme that is a few short.
const NAMED: usize = 8;

#[derive(Default)]
pub(super) struct PacksState {
    packs: bool,
    all_groups: bool,
}

/// The page's readings of one deck, kept until it changes (`Memo`).
pub(super) struct Seen {
    groups: Vec<Group>,
    wipes: Vec<Wipe>,
    near: Vec<Near>,
    /// Per shipped pack: the swaps that bring the deck to it.
    changes: Vec<Option<Change>>,
}

fn table_name(t: &str) -> &str {
    match t {
        "realistic" => "against decks like your real opponents'",
        "stress" => "against stronger versions of them",
        "peer" => "against other league decks",
        t => t,
    }
}

/// "+2.1 ± 0.4 points against decks like your real opponents'".
fn gain_row(ui: &mut Ui, r: &Row) {
    // (Adding zero turns "-0.0" into "+0.0".)
    let gain = (r.gain * 10.0).round() / 10.0 + 0.0;
    let text = RichText::new(format!("{:+.1} ± {:.1} points", gain, r.gain_se)).strong();
    ui.horizontal_wrapped(|ui| {
        ui.label(if r.gain >= 2.0 * r.gain_se { text.color(GOOD) } else { text });
        ui.label(table_name(&r.table));
    });
}

/// "a", "a and b", "a, b and c".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {}", rest.join(", "), last),
    }
}

fn cards_word(n: usize) -> String {
    if n == 1 { "1 card".into() } else { format!("{n} cards") }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Card names as links, wrapped.
fn names(ui: &mut Ui, lead: &str, cards: &[String], acts: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        // Even rows: the first would be as tall as a button.
        ui.spacing_mut().interact_size.y = 18.0;
        ui.spacing_mut().item_spacing = egui::vec2(5.0, 6.0);
        ui.label(RichText::new(lead).weak());
        for (i, n) in cards.iter().enumerate() {
            // (Many names have a comma of their own.)
            if i > 0 {
                ui.label(RichText::new("·").weak());
            }
            if ui.link(n).clicked() {
                acts.push(Action::Select(n.clone()));
            }
        }
    });
}

impl GuiApp {
    fn packs_seen(&mut self) -> std::rc::Rc<Seen> {
        if self.memo.packs.is_none() {
            let (deck, db, coll, rules) = (&self.deck, &self.db, &self.coll, &self.rules);
            self.memo.packs = Some(std::rc::Rc::new(Seen {
                groups: synergy::groups(deck, db, rules),
                wipes: synergy::wipes(deck, db),
                near: synergy::near(deck, db, coll, rules),
                changes: theme_packs::all()
                    .iter()
                    .map(|p| theme_packs::change(p, deck, db, coll, rules))
                    .collect(),
            }));
        }
        self.memo.packs.clone().expect("just made")
    }

    pub(super) fn packs_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        page_title(ui, "Packs & synergy");
        if theme_packs::SAMPLE {
            ui.label(RichText::new("MADE-UP PACKS: a test build. None of these numbers are real.").strong().color(WARN));
        }
        if self.deck.commander.is_none() || self.deck.main_count() == 0 {
            ui.label("Open or build a deck first.");
            if ui.button("Go to the Builder").clicked() {
                self.tab = Tab::Build;
            }
            return;
        }
        ui.horizontal(|ui| {
            for (packs, name) in [(false, "My deck"), (true, "Packs")] {
                if ui.selectable_label(self.packs.packs == packs, name).clicked() {
                    self.packs.packs = packs;
                }
            }
        });
        let seen = self.packs_seen();
        let id = if self.packs.packs { "packs_scroll" } else { "synergy_scroll" };
        egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            if self.packs.packs {
                self.pack_list(ui, &seen, acts);
            } else {
                self.synergy_page(ui, &seen, acts);
            }
        });
    }

    // ------------------------------------------------------------------ my deck

    fn synergy_page(&mut self, ui: &mut Ui, seen: &Seen, acts: &mut Vec<Action>) {
        help(
            ui,
            "Which cards work together, which get in each other's way, and themes you are close to.",
            "Read from the cards' rules text. It shows how the cards connect, not how many games that wins: in a big singleton deck you seldom draw two particular cards together, so a group matters more the more cards it has.",
        );
        columns_or_stack(ui, 2, |col, ui| {
            // (Columns stretch wrapped lines to their full width.)
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                if col == 0 {
                    panel(ui, "Cards that help each other", |ui| self.group_list(ui, seen, acts));
                } else {
                    panel(ui, "Watch out for", |ui| self.clash_list(ui, seen, acts));
                    ui.add_space(8.0);
                    panel(ui, "Themes you're a few cards short of", |ui| self.near_list(ui, seen, acts));
                }
            });
        });
    }

    fn group_list(&mut self, ui: &mut Ui, seen: &Seen, acts: &mut Vec<Action>) {
        let fed: Vec<&Group> = seen.groups.iter().filter(|g| g.links()).collect();
        if fed.is_empty() {
            ui.label("No card in this deck clearly rewards another: each one stands on its own.");
            return;
        }
        let show = if self.packs.all_groups { fed.len() } else { FIRST };
        for g in fed.iter().take(show) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(capital(&g.about)).strong());
                if g.commander {
                    ui.label(RichText::new("your commander wants these").small().color(GOOD));
                }
            });
            names(ui, "Better with them:", &g.rewards, acts);
            names(ui, &format!("Supplied by {}:", g.feeds.len()), &g.feeds, acts);
            ui.add_space(8.0);
        }
        if fed.len() > FIRST {
            let text = if self.packs.all_groups {
                "Show fewer".to_string()
            } else {
                format!("Show all {}", fed.len())
            };
            if ui.button(text).clicked() {
                self.packs.all_groups = !self.packs.all_groups;
            }
        }
    }

    fn clash_list(&mut self, ui: &mut Ui, seen: &Seen, acts: &mut Vec<Action>) {
        let mut any = false;
        // Measured ones first.
        for p in theme_packs::all().iter().filter(|p| p.kind == Kind::Clash) {
            let with = p.measured_with(self.deck.commander.as_deref());
            let Some((c, size)) = with.and_then(|c| Some((c, p.clash_in(c, &self.deck)?))) else {
                continue;
            };
            any = true;
            ui.label(RichText::new(&p.title).strong());
            ui.label(&p.why);
            let ours: Vec<String> =
                p.cards().filter(|n| self.deck.used(n) > 0).cloned().collect();
            names(ui, "In your deck:", &ours, acts);
            for r in p.results(c, size) {
                ui.label(
                    RichText::new(format!(
                        "Win rate from having both: {:+.1} ± {:.1} points {}.",
                        r.synergy,
                        r.synergy_se,
                        table_name(&r.table)
                    ))
                    .color(WARN),
                );
            }
            self.tested_with(ui, with);
            ui.add_space(8.0);
        }
        for w in &seen.wipes {
            any = true;
            ui.horizontal_wrapped(|ui| {
                if ui.link(RichText::new(&w.card).strong()).clicked() {
                    acts.push(Action::Select(w.card.clone()));
                }
                ui.label("can kill your own creatures.");
            });
            let of = format!("of the {} other creatures in your deck", w.creatures);
            ui.label(match w.ways.as_slice() {
                [(way, n)] if way.is_empty() => format!("It hits {n} {of}."),
                ways => {
                    let each: Vec<String> =
                        ways.iter().map(|(way, n)| format!("{n} with {way}")).collect();
                    format!("Of the {} other creatures in your deck it hits {}.", w.creatures, listed(&each))
                }
            });
            ui.add_space(8.0);
        }
        for g in synergy::hungry(&seen.groups) {
            any = true;
            ui.label(RichText::new(format!("Few {}", g.about)).strong());
            names(ui, "Wanted by:", &g.rewards, acts);
            ui.label(format!(
                "The deck has {}; about {} would make this work reliably.",
                g.feeds.len(),
                g.wanted
            ));
            ui.add_space(8.0);
        }
        if any {
            ui.label(RichText::new("A board wipe can still be worth it: you choose when to play it.").small().weak());
        } else {
            ui.label("Nothing found: no wipe that hits your own creatures, and no card waiting for others you don't have.");
        }
    }

    fn near_list(&mut self, ui: &mut Ui, seen: &Seen, acts: &mut Vec<Action>) {
        if seen.near.is_empty() {
            ui.label("None: no theme in this deck is within a few cards of complete.");
            return;
        }
        for n in &seen.near {
            let a = &ARCHETYPES[n.index];
            ui.horizontal_wrapped(|ui| {
                if ui.link(RichText::new(a.name).strong()).on_hover_text(a.plan).clicked() {
                    self.arch.selected = Some(n.index);
                    self.tab = Tab::Archetypes;
                }
                ui.label(format!("{} of about {} cards", n.have, n.wanted));
                ui.label(RichText::new("not tested").small().color(WARN));
            });
            if n.owned.is_empty() {
                ui.label(RichText::new("No other card you can add.").weak());
            } else {
                let more = n.owned.len().saturating_sub(NAMED);
                names(ui, self.can_add(), &n.owned[..n.owned.len() - more], acts);
                if more > 0 {
                    ui.label(RichText::new(format!("and {more} more")).small().weak());
                }
            }
            ui.add_space(8.0);
        }
        ui.label(RichText::new("Nobody has measured whether filling these wins more games.").small().weak());
    }

    // ------------------------------------------------------------------ packs

    /// Without collection limits any card can go in, owned or not.
    fn can_add(&self) -> &'static str {
        if self.rules.enforce_collection { "You own:" } else { "You can add:" }
    }

    /// Says when the numbers come from another commander's deck.
    fn tested_with(&self, ui: &mut Ui, with: Option<&str>) {
        match with {
            Some("any") | None => {}
            Some(c) if Some(c) == self.deck.commander.as_deref() => {}
            Some(c) => {
                ui.label(
                    RichText::new(format!("Tested in a {c} deck, not with your commander.")).color(WARN),
                );
            }
        }
    }

    fn pack_list(&mut self, ui: &mut Ui, seen: &Seen, acts: &mut Vec<Action>) {
        help(
            ui,
            "Groups of cards that won more games together in tests.",
            "Each pack was put into a real deck in place of that deck's own cards, and both played the same simulated games. The gain is the difference in win rate, in points, with its margin of error.",
        );
        let commander = self.deck.commander.clone();
        let (mut good, mut flat) = (Vec::new(), Vec::new());
        for (p, change) in theme_packs::all().iter().zip(&seen.changes) {
            if p.kind == Kind::Clash || !p.fits(&self.deck, &self.db) {
                continue;
            }
            let Some(with) = p.measured_with(commander.as_deref()) else {
                continue;
            };
            let sizes = p.paying_sizes(with);
            if !sizes.is_empty() {
                good.push((p, with, sizes, change));
            } else {
                let sizes = p.flat_sizes(with);
                if !sizes.is_empty() {
                    flat.push((p, with, sizes));
                }
            }
        }
        if good.is_empty() {
            panel(ui, "No pack to suggest yet", |ui| {
                ui.label(if flat.is_empty() {
                    "Packs are still being tested. One appears here only after it has won more games in a real deck, so for now there is nothing to recommend."
                } else {
                    "None of the packs tested so far won more games in a deck like yours."
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Themes your cards come close to, untested:");
                    if ui.link("My deck").clicked() {
                        self.packs.packs = false;
                    }
                    if ui.link("Archetypes").clicked() {
                        self.tab = Tab::Archetypes;
                    }
                });
            });
            ui.add_space(8.0);
        }
        for (p, with, sizes, change) in good {
            panel(ui, &p.title, |ui| self.pack_body(ui, p, with, &sizes, change.as_ref(), acts));
            ui.add_space(8.0);
        }
        if !flat.is_empty() {
            panel(ui, "Tested, no gain that held up", |ui| {
                for (p, with, sizes) in flat {
                    ui.label(RichText::new(&p.title).strong());
                    ui.label(&p.why);
                    for size in sizes {
                        ui.label(format!("With {size} of these cards in the deck:"));
                        for r in p.results(with, size) {
                            gain_row(ui, r);
                        }
                    }
                    self.tested_with(ui, Some(with));
                    ui.add_space(6.0);
                }
            });
        }
    }

    fn pack_body(
        &mut self,
        ui: &mut Ui,
        p: &Pack,
        with: &str,
        sizes: &[usize],
        change: Option<&Change>,
        acts: &mut Vec<Action>,
    ) {
        ui.label(&p.why);
        ui.add_space(4.0);
        let playing = p.playing(with, &self.deck);
        let size = change.map(|c| c.size).or(playing.map(|p| p.0)).unwrap_or(sizes[0]);
        ui.label(RichText::new(format!("With {} of these cards in the deck:", size)).strong());
        for r in p.results(with, size) {
            gain_row(ui, r);
        }
        self.tested_with(ui, Some(with));
        ui.add_space(4.0);
        let (mut deck, mut own, mut lack) = (Vec::new(), Vec::new(), Vec::new());
        for n in p.cards() {
            match theme_packs::have(n, &self.deck, &self.db, &self.coll, &self.rules) {
                Have::InDeck => deck.push(n.clone()),
                Have::Owned => own.push(n.clone()),
                Have::Missing => lack.push(n.clone()),
                Have::CannotPlay => {}
            }
        }
        for (lead, cards) in [
            ("In your deck:", &deck),
            (self.can_add(), &own),
            ("You don't own:", &lack),
        ] {
            if !cards.is_empty() {
                names(ui, lead, cards, acts);
            }
        }
        ui.add_space(4.0);
        let Some(c) = change else {
            ui.label(if let Some((n, exact)) = playing {
                RichText::new(if exact {
                    format!("Your deck already plays this pack with {n} cards, a size that won.")
                } else {
                    format!("Your deck already plays {n} cards of this pack, though not the same ones that were tested.")
                })
                .color(GOOD)
            } else if deck.len() + own.len() < sizes[0] {
                RichText::new(format!(
                    "You need {} more to reach the smallest size that won.",
                    cards_word(sizes[0] - deck.len() - own.len())
                ))
            } else {
                RichText::new("Your deck has no cards it can spare for it.")
            });
            return;
        };
        ui.label(RichText::new("What to change").strong());
        for (cut, add) in &c.swaps {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Out").weak());
                if ui.link(cut).clicked() {
                    acts.push(Action::Select(cut.clone()));
                }
                ui.label(RichText::new("in").weak());
                if ui.link(RichText::new(add).color(GOOD)).clicked() {
                    acts.push(Action::Select(add.clone()));
                }
            });
        }
        if c.had > 0 {
            ui.label(format!(
                "You already play {} of the {}, so expect less than the full gain.",
                c.had, c.size
            ));
        }
        if !c.as_tested {
            ui.label("You don't have every card that was tested, so later ones in the pack fill in.");
        }
        ui.label(
            RichText::new("The cards to take out are your deck's lowest rated ones. This exact swap hasn't been played: test it in the Lab.")
                .small()
                .weak(),
        );
        let word = if c.swaps.len() == 1 { "Make this swap".into() } else { format!("Make these {} swaps", c.swaps.len()) };
        if ui.button(word).on_hover_text("Undo brings the old deck back").clicked() {
            acts.push(Action::ApplyDeck(
                c.deck.clone(),
                format!("Put the {} pack in. Undo goes back.", p.title),
            ));
        }
    }
}
