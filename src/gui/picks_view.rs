//! League > Picks & trades: what to buy with this round's Value Points, what to trade in for
//! it and which card each buy replaces (`crate::picks`), with a button that plays the
//! leading cards in the deck. The Draft helper shows the same numbers for a pack.

use super::home::{card as panel, help};
use super::{Action, GuiApp, cards, columns_or_stack, cost_widget, page_title, small_btn, text_row};
use crate::card::Card;
use crate::deck::Deck;
use crate::league;
use crate::optimize::ClaimReport;
use crate::picks::{Basis, Judge, MAX_BUDGET, Origin, Pick, Plans, ROUND_FILE, Round, Tested};
use eframe::egui::{self, Color32, RichText, ScrollArea, Sense, Ui};

const GOOD: Color32 = Color32::from_rgb(130, 220, 140);
const BAD: Color32 = Color32::from_rgb(255, 150, 110);
const GOLD: Color32 = Color32::from_rgb(255, 205, 80);

/// How many cards one press of the test button plays.
const TEST_CARDS: usize = 8;
/// Rows of the offers list before "Show more".
const ROWS: usize = 12;

#[derive(Default)]
pub struct PicksState {
    round: Round,
    /// Played results, and the deck they were played in.
    tested: Option<(Deck, Tested)>,
    /// Bumped with each result.
    stamp: u32,
    query: String,
    /// Offers from one source only.
    only: Option<Origin>,
    /// Best value for the VP first, instead of the biggest gain.
    per_vp: bool,
    rows: usize,
}

impl PicksState {
    pub fn load(data_dir: &std::path::Path) -> PicksState {
        PicksState { round: Round::load(data_dir), rows: ROWS, ..Default::default() }
    }

    /// Keeps a finished test's results. Results for another version of the deck are dropped.
    pub fn add_results(&mut self, deck: Deck, r: &ClaimReport) {
        if self.tested.as_ref().is_none_or(|(d, _)| !same_cards(d, &deck)) {
            self.tested = Some((deck, Tested::new()));
        }
        if let Some((_, t)) = &mut self.tested {
            for c in &r.claims {
                t.insert(c.card.clone(), (c.confirmed.unwrap_or(c.screened), c.cut.clone()));
            }
        }
        self.stamp += 1;
    }

    fn results(&self, deck: &Deck) -> Tested {
        match &self.tested {
            Some((d, t)) if same_cards(d, deck) => t.clone(),
            _ => Tested::new(),
        }
    }
}

fn same_cards(a: &Deck, b: &Deck) -> bool {
    a.commanders() == b.commanders() && a.cards == b.cards
}

/// The offers and plans for one set of numbers.
pub struct Judged {
    round: Round,
    stamp: u32,
    offers: std::rc::Rc<Vec<Pick>>,
    plans: Plans,
}

fn gain_text(p: &Pick) -> RichText {
    if p.basis == Basis::Unknown {
        return RichText::new("  ?  ").monospace().weak();
    }
    signed(p.gain, p.se)
}

/// "+1.6 ± 0.7": green when the gain is clear, red when the loss is.
fn signed(gain: f32, se: f32) -> RichText {
    let t = RichText::new(format!("{gain:+.1} ± {se:.1}")).monospace();
    if gain >= 2.0 * se {
        t.color(GOOD).strong()
    } else if gain <= -2.0 * se {
        t.color(BAD)
    } else {
        t.strong()
    }
}

fn basis_hover(p: &Pick) -> &'static str {
    match p.basis {
        Basis::Tested => "Win-rate points, played in your deck and combined with the card values",
        Basis::Values => "Win-rate points, estimated from the card values. Test it to be surer",
        Basis::Unknown => "This card has no measured value: test it",
    }
}

/// "- 20 +" for a number, with buttons a thumb can hit.
fn number(ui: &mut Ui, label: &str, hover: &str, v: &mut u32, max: u32, step: u32) {
    ui.horizontal(|ui| {
        if ui.add_enabled(*v > 0, egui::Button::new(" - ")).clicked() {
            *v = v.saturating_sub(step);
        }
        ui.label(RichText::new(v.to_string()).strong().size(16.0));
        if ui.add_enabled(*v < max, egui::Button::new(" + ")).clicked() {
            *v = (*v + step).min(max);
        }
        ui.label(label).on_hover_text(hover);
    });
}

impl GuiApp {
    fn save_round(&mut self) {
        if let Err(e) = self.picks.round.save(&self.data_dir) {
            self.status = format!("Couldn't save {ROUND_FILE}: {e}");
        }
    }

    /// Works out the offers and plans again when a number, the deck, the pool or a test
    /// result changed.
    fn judge_offers(&mut self) {
        let fresh = self
            .memo
            .picks
            .as_ref()
            .is_some_and(|j| j.round == self.picks.round && j.stamp == self.picks.stamp);
        if fresh {
            return;
        }
        self.memo.picks = None;
        let Some(judge) = Judge::new(&self.deck, &self.db, &self.rules) else {
            return;
        };
        let round = self.picks.round.clone();
        let gone = crate::upgrades::unavailable(&self.data_dir);
        let tested = self.picks.results(&self.deck);
        let offers =
            crate::picks::on_offer(&judge, &self.coll, &self.public_pool, &gone, &round, &tested);
        let plans = crate::picks::plan(&judge, &offers, &self.coll, &round);
        self.memo.picks =
            Some(Judged { round, stamp: self.picks.stamp, offers: offers.into(), plans });
    }

    /// A card's name: click to look at it.
    fn card_name(&mut self, ui: &mut Ui, card: &Card, acts: &mut Vec<Action>) {
        let text = RichText::new(&card.name)
            .strong()
            .color(cards::lighten_for_text(cards::frame_color(card)));
        let resp = ui.add(egui::Label::new(text).sense(Sense::click()));
        if self.with_zoom(resp, card, None).clicked() {
            acts.push(Action::Select(card.name.clone()));
        }
    }

    pub(super) fn picks_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        page_title(ui, "Picks & trades");
        self.judge_offers();
        if self.memo.picks.is_none() {
            ui.label("Choose a commander and build a deck first (Deck > Commanders). Then this page shows which cards are worth getting for it and what to give up for them.");
            return;
        }
        help(
            ui,
            "The best cards to get this round, and what to trade in for them.",
            "Each card on offer (the trade pool, the Shop, the Skill Tree) is judged by how many win-rate points your deck gains with it in place of its weakest card. The plan then picks the cards that gain the most together for your VP, and the spare cards that cost you least to trade in, within the league's rules: at least 10 VP of trade-ins a round, picks cost twice a card's trade-in value, a rare pick needs a rare traded in, one Shop item a session. The numbers are estimates until you press Test.",
        );
        let (have, want) = (self.deck.main_count(), self.deck.main_target(&self.rules));
        if have != want {
            ui.label(
                RichText::new(format!("Your deck has {have} of {want} cards. Finish it first: these numbers are for a full deck."))
                    .color(BAD),
            );
        }
        let round = self.picks.round.clone();
        if Self::narrow(ui) {
            ScrollArea::vertical().id_salt("picks_narrow").auto_shrink([false, false]).show(ui, |ui| {
                self.plan_panels(ui, acts);
                ui.add_space(10.0);
                self.offers_list(ui, acts);
                ui.add_space(10.0);
                self.reference(ui, acts);
            });
        } else {
            ui.add_space(4.0);
            columns_or_stack(ui, 2, |col, ui| {
                ScrollArea::vertical().id_salt(("picks", col)).auto_shrink([false, false]).show(ui, |ui| {
                    // A column stretches buttons and text to its full width; these shouldn't be.
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        if col == 0 {
                            self.plan_panels(ui, acts);
                            ui.add_space(10.0);
                            self.reference(ui, acts);
                        } else {
                            self.offers_list(ui, acts);
                        }
                    });
                });
            });
        }
        if self.picks.round != round {
            self.save_round();
        }
    }

    // ------------------------------------------------------------------ the plan

    fn plan_panels(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let Some(j) = &self.memo.picks else { return };
        let (offers, plans) = (j.offers.clone(), j.plans.clone());
        let budget = self.picks.round.budget;
        panel(ui, &format!("Best way to spend up to {budget} VP"), |ui| {
            let no_pool = self.public_pool.counts.is_empty() && self.picks.round.extra.is_empty();
            if no_pool {
                ui.label(
                    RichText::new("Only the Shop and Skill Tree are counted: the trade pool isn't in the app yet. Paste it further down, or add cards by name.")
                        .color(GOLD),
                );
            }
            match &plans.best {
                Err(e) => {
                    ui.label(RichText::new(e).color(BAD));
                }
                Ok(plan) => {
                    if plan.picks.is_empty() {
                        ui.label("Buy nothing: no card on offer is worth its trade-ins. You still owe the weekly minimum.");
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(signed(plan.expected, plan.se).size(18.0));
                            ui.label("win-rate points").on_hover_text("Less than the picks added up: cards chosen together overlap, so each one after the best counts for two thirds");
                        });
                        ui.label(RichText::new("Get").strong().color(GOOD));
                    }
                    for (i, cut) in &plan.picks {
                        let p = &offers[*i];
                        text_row(ui, |ui| {
                            self.card_name(ui, &p.card, acts);
                            ui.label(RichText::new(price(p)).color(GOLD));
                            ui.label(RichText::new(format!("in place of {cut}")).weak());
                            if !p.card.is_land()
                                && ui
                                    .link(RichText::new("don't cut it").small())
                                    .on_hover_text(format!("Puts {cut} on your always-keep list: nothing replaces it"))
                                    .clicked()
                            {
                                acts.push(Action::Keep(cut.clone(), true));
                            }
                        });
                    }
                    ui.label(RichText::new("Trade in").strong().color(BAD));
                    for g in &plan.gives {
                        text_row(ui, |ui| {
                            self.card_name(ui, &g.card, acts);
                            ui.label(RichText::new(format!("{} VP", g.vp)).color(GOLD));
                            ui.label(RichText::new(&g.why).weak());
                        });
                    }
                    if plan.gives.iter().any(|g| g.from_deck) {
                        ui.label(
                            RichText::new("A trade-in comes out of your deck. If someone else gets the card you picked, that slot is empty: put a spare in.")
                                .small()
                                .color(BAD),
                        );
                    }
                    let (vp_in, credit) = (plan.vp_in(), self.picks.round.credit());
                    let left = (vp_in + credit).saturating_sub(plan.cost);
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!(
                            "{vp_in} VP traded in{} - {} VP spent = {left} VP left{}",
                            if credit > 0 { format!(" + {credit} VP from wins") } else { String::new() },
                            plan.cost,
                            if left > 0 { " (lost: VP doesn't carry over)" } else { "" }
                        ))
                        .small(),
                    );
                }
            }
            ui.add_space(6.0);
            let r = &mut self.picks.round;
            number(ui, "VP to spend", "The most the plan may spend, trade-ins and wins together", &mut r.budget, MAX_BUDGET, 2);
            number(ui, "games won since the last round", "Each win adds 5 VP to spend. It doesn't count toward the 10 VP minimum", &mut r.wins, 10, 1);
            if plans.ladder.len() > 1 {
                ui.label(RichText::new("What more VP buys (tap one to plan it):").small());
                ui.horizontal_wrapped(|ui| {
                    for (vp, gain) in plans.ladder.iter().take(8) {
                        if small_btn(ui, format!("{vp} VP {gain:+.1}")).clicked() {
                            r.budget = *vp;
                        }
                    }
                });
            }
            egui::CollapsingHeader::new("Debt, Skill Tree and Shop so far").id_salt("round_more").show(ui, |ui| {
                number(ui, "Skill Tree cards bought", "Each one makes the next 2 VP dearer: 5, 7, 9 ...", &mut r.tree_bought, 9, 1);
                number(ui, "VP of debt", "A shortfall carried from an earlier round. No pick is allowed until this round's trade-ins cover it on top of the 10 VP", &mut r.debt, 40, 1);
                ui.checkbox(&mut r.shop_used, "Shop item already bought this session");
            });
        });
    }

    // ------------------------------------------------------------------ the offers

    /// The button that plays `names` in the deck, or the running test's progress.
    pub(super) fn test_button(&mut self, ui: &mut Ui, names: &[String], label: &str) {
        if let Some(job) = &self.opt.job {
            ui.add(
                egui::ProgressBar::new(job.fraction())
                    .desired_width(ui.available_width().min(320.0))
                    .text(job.label()),
            );
            if ui.button("Stop").clicked() {
                job.cancel();
            }
            return;
        }
        let ready = self.deck.commander.is_some() && !names.is_empty();
        let text = format!("{label} ({})", test_time(names.len()));
        let r = ui.add_enabled(ready, egui::Button::new(text)).on_hover_text(
            "Plays each card in your deck in place of a weak one, against your next table and decks about as strong as yours, then plays the best ones again on fresh games",
        );
        if r.clicked() {
            self.opt.names_next = Some(names.to_vec());
            self.start_opt(true, crate::lab::Effort::QUICK);
            self.opt.names_next = None;
        }
    }

    fn offers_list(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let Some(j) = &self.memo.picks else { return };
        let offers = j.offers.clone();
        ui.label(RichText::new("Best cards on offer").strong().size(16.0));
        let planned: Vec<&str> = j.plans.best.iter().flat_map(|p| &p.picks).map(|(i, _)| offers[*i].card.name.as_str()).collect();
        // The plan's cards first, then the leaders, then lands nobody measured.
        let mut test: Vec<&Pick> = offers.iter().filter(|p| p.basis != Basis::Tested).collect();
        test.sort_by_key(|p| match p.basis {
            _ if planned.contains(&p.card.name.as_str()) => 0,
            Basis::Unknown => 2,
            _ => 1,
        });
        let test: Vec<String> = test.iter().take(TEST_CARDS).map(|p| p.card.name.clone()).collect();
        let any_tested = offers.iter().any(|p| p.basis == Basis::Tested);
        let label = format!("Test the {} {}", if any_tested { "next" } else { "best" }, test.len());
        self.test_button(ui, &test, &label);
        if let Some(note) = self.db.sim_values.stale_note() {
            ui.label(RichText::new("The estimates use card values measured on an older version of the simulator: test before you spend.").small().color(GOLD))
                .on_hover_text(note);
        }
        if self.deck.commander.as_deref() != Some(crate::picks::CHECKED_WITH)
            && offers.iter().any(|p| p.basis == Basis::Values)
        {
            ui.label(RichText::new("The estimates were checked with a Thanos deck. For a deck that wins less they can be several times too high: go by the tested cards.").small().color(GOLD));
        }
        ui.horizontal_wrapped(|ui| {
            for (o, name) in [(None, "All"), (Some(Origin::Pool), "Pool"), (Some(Origin::Shop), "Shop"), (Some(Origin::Tree), "Skill Tree")] {
                ui.selectable_value(&mut self.picks.only, o, name);
            }
            ui.separator();
            ui.selectable_value(&mut self.picks.per_vp, false, "Most gain");
            ui.selectable_value(&mut self.picks.per_vp, true, "Gain per VP");
        });
        let mut order: Vec<&Pick> =
            offers.iter().filter(|p| self.picks.only.is_none_or(|o| p.origin == o)).collect();
        if self.picks.per_vp {
            let per = |p: &Pick| p.gain / p.cost.max(1) as f32;
            order.sort_by(|a, b| per(b).total_cmp(&per(a)));
        }
        if order.is_empty() {
            ui.label(RichText::new("Nothing here yet. Paste the trade pool, or add a card by name.").weak());
        }
        ui.add_space(4.0);
        for p in order.iter().take(self.picks.rows) {
            self.offer_row(ui, p, planned.contains(&p.card.name.as_str()), acts);
        }
        let left = order.len().saturating_sub(self.picks.rows);
        if left > 0 && ui.button(format!("Show more ({left} left)")).clicked() {
            self.picks.rows += 25;
        }
        ui.add_space(8.0);
        ui.label("Add a card on offer:");
        let mut q = std::mem::take(&mut self.picks.query);
        if let Some(n) = self.name_search(ui, "offer_q", &mut q, true) {
            let shown = offers.iter().any(|p| p.card.name == n);
            let fits = Judge::new(&self.deck, &self.db, &self.rules)
                .zip(self.db.get(&n))
                .is_some_and(|(j, c)| j.fits(c, &self.coll));
            self.status = if shown {
                format!("{n} is already on the list.")
            } else if !fits {
                format!("{n} can't improve this deck: you own it, or it is outside your colours or on your never-use list.")
            } else {
                self.picks.round.extra.push(n.clone());
                format!("Added {n} to the cards on offer.")
            };
            q.clear();
        }
        self.picks.query = q;
    }

    fn offer_row(&mut self, ui: &mut Ui, p: &Pick, planned: bool, acts: &mut Vec<Action>) {
        let name = &p.card.name;
        text_row(ui, |ui| {
            ui.label(gain_text(p)).on_hover_text(basis_hover(p));
            self.card_name(ui, &p.card, acts);
            cost_widget(ui, &p.card.mana_cost, 13.0);
            ui.label(RichText::new(price(p)).color(GOLD));
            if p.origin == Origin::Pool {
                ui.label(RichText::new(&p.card.rarity).small().weak());
            }
        });
        ui.horizontal_wrapped(|ui| {
            let mut wanted = self.picks.round.wanted.contains(name);
            if ui
                .checkbox(&mut wanted, "I want this")
                .on_hover_text("Every plan includes it")
                .changed()
            {
                self.picks.round.wanted.retain(|n| n != name);
                if wanted {
                    self.picks.round.wanted.push(name.clone());
                }
            }
            if small_btn(ui, "Gone")
                .on_hover_text("Someone else has it or it can't be claimed: leave it out. You can bring it back below")
                .clicked()
            {
                self.set_gone(name, true);
            }
            let note = match p.basis {
                Basis::Tested => "tested · ",
                Basis::Unknown => "not measured · ",
                Basis::Values => "",
            };
            ui.label(RichText::new(format!("{note}for {}", p.cut)).small().weak())
                .on_hover_text(p.reasons.join("\n"));
            if planned {
                ui.label(RichText::new("in the plan").small().color(GOOD));
            }
        });
        ui.add_space(4.0);
    }

    fn set_gone(&mut self, name: &str, gone: bool) {
        let r = if gone {
            crate::upgrades::mark_unavailable(&self.data_dir, name)
        } else {
            crate::upgrades::mark_available(&self.data_dir, name)
        };
        self.status = match r {
            Ok(()) if gone => format!("{name} left out. \"Cards marked gone\" brings it back."),
            Ok(()) => format!("{name} is back on offer."),
            Err(e) => format!("Couldn't save: {e}"),
        };
        if gone {
            self.picks.round.wanted.retain(|n| n != name);
        }
        self.public_pool = crate::upgrades::load_public_pool(&self.data_dir);
        self.memo.picks = None;
    }

    // ------------------------------------------------------------------ the rest, folded

    fn reference(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let listed = self.public_pool.counts.len();
        egui::CollapsingHeader::new(if listed == 0 {
            "Paste the trade pool".to_string()
        } else {
            format!("Trade pool list ({listed} cards)")
        })
        .id_salt("pool_list")
        .default_open(listed == 0)
        .show(ui, |ui| {
            ui.label(RichText::new("Copy the pool from Mana Mixer's trade page and paste it here (Ctrl+V), or drop the file on the box.").small());
            ScrollArea::vertical().id_salt("public_scroll").max_height(140.0).show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.public_text)
                        .hint_text("1 Arbiter of Woe\n1 Incinerating Blast\n...")
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
            });
            let n = league::parse_import(&self.public_text).len();
            if ui.add_enabled(n > 0, egui::Button::new(format!("Save as the trade pool ({n} cards)"))).clicked() {
                self.status = match crate::upgrades::save_public_pool(&self.data_dir, &self.public_text) {
                    Ok(n) => {
                        self.public_pool = crate::upgrades::load_public_pool(&self.data_dir);
                        self.public_text.clear();
                        self.memo.picks = None;
                        format!("Saved {n} different cards as the trade pool.")
                    }
                    Err(e) => e,
                };
            }
        });
        let gone = crate::upgrades::unavailable(&self.data_dir);
        let extra = self.picks.round.extra.clone();
        if !gone.is_empty() || !extra.is_empty() {
            egui::CollapsingHeader::new("Cards marked gone or added by hand").id_salt("gone").show(ui, |ui| {
                for n in &gone {
                    ui.horizontal_wrapped(|ui| {
                        if small_btn(ui, "Bring back").clicked() {
                            self.set_gone(n, false);
                        }
                        ui.label(format!("{n} (gone)"));
                    });
                }
                for n in &extra {
                    ui.horizontal_wrapped(|ui| {
                        if small_btn(ui, "Remove").clicked() {
                            self.picks.round.extra.retain(|x| x != n);
                            self.picks.round.wanted.retain(|x| x != n);
                        }
                        ui.label(format!("{n} (added by hand)"));
                    });
                }
            });
        }
        egui::CollapsingHeader::new("Could come in packs").id_salt("packs").show(ui, |ui| self.pack_odds(ui, acts));
        egui::CollapsingHeader::new("What cards cost").id_salt("prices").show(ui, |ui| {
            for (what, vp) in [("Mythic", 8), ("Rare", 4), ("Uncommon", 2), ("Common", 1)] {
                ui.label(format!("{what}: {vp} VP traded in, {} VP to pick", vp * 2));
            }
            let next = self.picks.round.tree_bought + 1;
            ui.label(format!(
                "Skill Tree: the next card costs {} VP, and each one after it 2 VP more",
                league::staple_cost(next)
            ));
            ui.label(format!("Shop: {} VP each, one a session", league::SHOP_COST));
            ui.label("Each game you win: 5 VP, which doesn't count toward the 10 VP minimum");
            let worth: u32 = league::spares(&self.deck, &self.db, &self.coll, &self.rules).iter().map(|t| t.vp).sum();
            ui.label(format!("Your spare cards are worth {worth} VP in all."));
        });
    }

    fn pack_odds(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let next = league::upcoming_session().number;
        if self.memo.upgrades.is_none() {
            self.memo.upgrades =
                Some(crate::upgrades::upgrades(&self.deck, &self.db, &self.coll, &self.rules, next));
        }
        let ups = self.memo.upgrades.clone().unwrap_or_default();
        help(
            ui,
            &format!("Cards that would help and could be opened from Session {next} on."),
            "\"Your table\" is your 4-player draft table (you and 3 of the other 7, any seating equally likely); \"league\" is any of the 8 players, who might trade the card into the pool. Who opens which packs comes from the Season page. The odds use typical Play Booster rarity rates. A new set's cards appear once it is released and added (Settings > Update card database).",
        );
        if ups.is_empty() {
            ui.label(RichText::new("Nothing found.").weak());
        }
        for u in ups.iter().take(20) {
            text_row(ui, |ui| {
                ui.label(RichText::new(format!("{:+.1}", u.gain)).monospace().strong());
                self.card_name(ui, &u.card, acts);
                ui.label(RichText::new(&u.card.rarity).small().weak());
            });
            ui.label(RichText::new(crate::upgrades::describe(u)).small().weak());
        }
    }

    /// The Draft helper's line under a card: what the deck gains with it.
    pub(super) fn draft_gain(&mut self, ui: &mut Ui, card: &Card) {
        let key = (self.picks.stamp, card.name.clone());
        let line = match self.memo.draft_gains.get(&key) {
            Some(l) => l.clone(),
            None => {
                let l = Judge::new(&self.deck, &self.db, &self.rules)
                    .filter(|j| j.fits(card, &self.coll))
                    .and_then(|j| j.pick(card, Origin::Pack, 0, &self.picks.results(&self.deck)))
                    .filter(|p| p.basis != Basis::Unknown)
                    .map(|p| (p.gain, p.se, p.basis == Basis::Tested, p.cut));
                self.memo.draft_gains.insert(key, l.clone());
                l
            }
        };
        if let Some((gain, se, tested, cut)) = line {
            ui.label(signed(gain, se));
            ui.label(
                RichText::new(format!("{} in place of {cut}", if tested { "tested," } else { "estimated," })).small(),
            );
        }
    }
}

fn price(p: &Pick) -> String {
    match p.origin {
        Origin::Pool => format!("{} VP", p.cost),
        Origin::Pack => String::new(),
        o => format!("{} VP, {}", p.cost, o.label()),
    }
}

/// "about 4 min": the games `optimize::test_claims` plays for `n` cards, at this machine's
/// speed (8 cards took a 4-core computer's browser about 5 min; a phone is slower).
fn test_time(n: usize) -> String {
    let games = n * 2 * 800 * 2 + n.min(8) * 800 * 6;
    let minutes = games as f32 / crate::lab::budget_games(1.0).max(1) as f32;
    let minutes = if cfg!(target_arch = "wasm32") { 1.3 * minutes } else { minutes };
    format!("about {} min", minutes.ceil().max(1.0) as u32)
}
