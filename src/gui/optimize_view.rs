//! Playtest Lab > Optimise: the deck optimiser and the claim tester (see `crate::optimize`),
//! run on a background thread with progress and Stop.

use super::{Action, GuiApp};
use crate::lab::{Effort, Progress};
use crate::optimize::{ClaimReport, Opponents, OptReport};
use eframe::egui::{self, RichText, ScrollArea, Ui};
use std::sync::Arc;

pub use crate::optimize::JobResult as OptResult;

pub struct OptJob {
    progress: Arc<Progress>,
    rx: std::sync::mpsc::Receiver<OptResult>,
    started: web_time::Instant,
    what: &'static str,
}

impl OptJob {
    pub(super) fn fraction(&self) -> f32 {
        self.progress.fraction()
    }
    pub(super) fn label(&self) -> String {
        format!("{}: {}", self.what, self.progress.stage())
    }
    pub(super) fn cancel(&self) {
        self.progress.cancel();
    }
}

#[derive(Default)]
pub struct OptState {
    pub job: Option<OptJob>,
    pub report: Option<OptReport>,
    pub claims: Option<ClaimReport>,
    /// Score weight of the next table (0..1).
    pub table_weight: Option<f32>,
    /// The "not claimable" name box.
    pub unavailable_text: String,
    /// The running job is an auto-build's refine stage: its result is applied when it
    /// clearly beats the draft and the deck hasn't been edited meanwhile.
    pub auto_apply: bool,
    /// The next job is the refine stage (value-nominated swaps first).
    pub refine_next: bool,
    /// The next claims test plays these cards instead of the whole Public Pool (Picks &
    /// trades, the Draft helper).
    pub names_next: Option<Vec<String>>,
    /// The deck the running claims test plays them in.
    pub claims_deck: Option<crate::deck::Deck>,
    /// The next job is the card-interaction optimiser (`interact`).
    pub deep_next: bool,
}

impl GuiApp {
    fn opponents_for_opt(&self, weight: f32) -> (Vec<crate::playtest::Prepared>, f32) {
        (crate::table::gauntlet(&self.table, &self.db), weight)
    }

    /// The second stage of auto-build: a quick optimise whose result is applied by itself.
    pub(super) fn start_refine(&mut self) {
        if let Some(job) = self.opt.job.take() {
            job.cancel();
        }
        self.opt.refine_next = true;
        self.start_opt(false, Effort::REFINE);
        self.opt.refine_next = false;
        if self.opt.job.is_some() {
            self.opt.auto_apply = true;
            self.status = format!(
                "{} Refining it by playtests in the background (up to about 10 minutes)...",
                self.status
            );
        }
    }

    pub(super) fn start_opt(&mut self, claims: bool, effort: Effort) {
        if self.opt.job.is_some() {
            return;
        }
        let Some(cmd) = self
            .deck
            .commander
            .as_ref()
            .and_then(|c| self.db.get(c))
            .cloned()
        else {
            self.status = "Choose a commander first.".into();
            return;
        };
        let weight = self
            .opt
            .table_weight
            .unwrap_or(crate::optimize::DEFAULT_TABLE_WEIGHT);
        let (table, weight) = self.opponents_for_opt(weight);
        let names: Vec<String> = self
            .opt
            .names_next
            .take()
            .unwrap_or_else(|| self.public_pool.counts.keys().cloned().collect());
        self.opt.claims_deck = claims.then(|| self.deck.clone());
        if claims && names.is_empty() {
            self.status = "No Public Pool list yet: paste it on the Picks & trades page first.".into();
            return;
        }
        let (db, coll, rules, deck) = (
            self.db.clone(),
            self.coll.clone(),
            self.rules.clone(),
            self.deck.clone(),
        );
        let refine = self.opt.refine_next;
        let deep = self.opt.deep_next && !claims;
        // The app's time budget for the effort (claims tests are short and unbudgeted; the
        // deep optimiser sizes itself by its plan).
        let progress = Arc::new(if claims || deep {
            Progress::new()
        } else {
            Progress::for_effort(if refine { Effort::REFINE } else { effort }, 1)
        });
        let p = progress.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        if deep {
            // The card-interaction optimiser (`interact`): random multi-swap variants of the
            // deck on paired games, a model of each card's worth in this deck, swaps chosen
            // on it and kept only on fresh games. On the web its games are split over the
            // workers (phones and low-memory devices run the small plan); with no workers it
            // doesn't start, since on the page it would freeze the tab for hours.
            #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
            {
                let (plan, rounds) = deep_plan();
                if !crate::webjobs::deep(
                    &deck,
                    &coll,
                    &rules,
                    plan,
                    rounds,
                    weight,
                    progress.clone(),
                    tx.clone(),
                ) {
                    self.status =
                        "Deep optimise needs web workers, which this browser didn't start.".into();
                    return;
                }
            }
            #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
            crate::par::spawn(move || {
                let opp = Opponents {
                    table,
                    league: crate::table::peer_field(&db, &rules),
                    table_weight: weight,
                };
                let r = OptResult::Opt(crate::interact::optimize(
                    &deck,
                    &db,
                    &coll,
                    &rules,
                    &opp,
                    &crate::interact::Plan::default(),
                    crate::interact::ROUNDS,
                    &p,
                ));
                let _ = tx.send(r);
            });
        } else {
            #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
            let on_workers = crate::webjobs::opt(
                &cmd.name,
                &deck,
                &coll,
                &rules,
                claims,
                &names,
                effort,
                refine,
                weight,
                progress.clone(),
                tx.clone(),
            );
            #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
            let on_workers = false;
            if !on_workers {
                crate::par::spawn(move || {
                    let opp = Opponents {
                        table,
                        league: crate::table::peer_field(&db, &rules),
                        table_weight: weight,
                    };
                    let r = crate::optimize::run_job(
                        &cmd, &deck, &db, &coll, &rules, &opp, claims, &names, effort, refine, &p,
                    );
                    let _ = tx.send(r);
                });
            }
        }
        self.opt.job = Some(OptJob {
            progress,
            rx,
            started: web_time::Instant::now(),
            what: if claims {
                "Testing cards"
            } else {
                "Optimising"
            },
        });
    }

    pub(super) fn poll_opt(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.opt.job else {
            return;
        };
        match job.rx.try_recv() {
            Ok(r) => {
                self.opt.job = None;
                match r {
                    OptResult::Opt(Some(rep)) => {
                        let auto = std::mem::take(&mut self.opt.auto_apply);
                        let clear = rep.final_gain.is_some_and(|g| g.score.z() >= 2.0);
                        if auto && clear && rep.start == self.deck && rep.best != self.deck {
                            let g = rep.final_gain.map_or(0.0, |g| g.score.gain * 100.0);
                            let n = crate::optimize::differences(&rep.start, &rep.best).len() / 2;
                            self.history.push(self.deck.clone());
                            self.deck = rep.best.clone();
                            self.rev += 1;
                            self.autosave();
                            self.status = format!(
                                "Refined by playtests: {} change{} worth {:+.1} win-rate points on fresh games. Undo goes back to the draft; details under Playtest > Optimise.",
                                n,
                                if n == 1 { "" } else { "s" },
                                g
                            );
                        } else if auto {
                            self.status = if rep.start != self.deck {
                                "Playtest refinement finished, but the deck was edited meanwhile: see Playtest > Optimise to apply it.".into()
                            } else {
                                "Playtests found nothing clearly better than this build.".into()
                            };
                        } else {
                            self.status = "Deck optimiser finished.".into();
                        }
                        self.opt.report = Some(rep);
                    }
                    OptResult::Claims(Some(rep)) => {
                        self.status = "Card test finished.".into();
                        if let Some(deck) = self.opt.claims_deck.take() {
                            self.picks.add_results(deck, &rep);
                        }
                        self.opt.claims = Some(rep);
                    }
                    _ => {
                        self.opt.auto_apply = false;
                        self.status = "Stopped.".into()
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.opt.job = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(300))
            }
        }
    }

    pub(super) fn optimize_view(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        super::home::help(
            ui,
            "Finds the strongest version of your deck by playtests, and tests what you could claim.",
            "Optimise: whole-deck builds are raced against yours, then single swaps are searched round after round, and the result is checked against your deck on fresh games, so a lucky first run can't fool it. Claims: every Public Pool card you could claim is played in your deck and ranked by its gain.",
        );
        let at_table = self.table.next_count(&self.db);
        ui.horizontal_wrapped(|ui| {
            ui.label("Weight of your next table:");
            let mut w = self.opt.table_weight.unwrap_or(crate::optimize::DEFAULT_TABLE_WEIGHT) * 100.0;
            if ui
                .add_enabled(
                    at_table > 0,
                    egui::Slider::new(&mut w, 0.0..=100.0).step_by(10.0).suffix("%"),
                )
                .on_hover_text("How much of the score comes from your ticked next table (the rest: a peer field: decks about as strong as yours)")
                .changed()
            {
                self.opt.table_weight = Some(w / 100.0);
            }
            if at_table == 0 {
                ui.label(RichText::new("no next table ticked: peer field only").weak());
            }
        });
        let has_cmd = self.deck.commander.is_some();
        ui.horizontal_wrapped(|ui| {
            if let Some(job) = &self.opt.job {
                let f = job.progress.fraction();
                let secs = job.started.elapsed().as_secs_f32();
                // A live estimate once a little of the job is done (its games are the work).
                let left = if f > 0.02 && secs > 20.0 {
                    format!(", about {} left", minutes(secs * (1.0 - f) / f))
                } else {
                    String::new()
                };
                ui.add(egui::ProgressBar::new(f).desired_width(ui.available_width().min(320.0)).text(format!(
                    "{}: {}",
                    job.what,
                    job.progress.stage()
                )));
                // Outside the bar, so a long stage name doesn't hide it.
                ui.label(format!("{}{}", minutes_elapsed(secs), left));
                if ui.button("Stop").clicked() {
                    job.progress.cancel();
                }
            } else {
                // On phones and low-memory devices Deep optimise's small plan comes first,
                // highlighted: the most gain for the time (about +1 in ~8 min in a 4-worker
                // browser, SMALL_PLAN.md; quick about +0.2, WEB_QUICK_PLAN.md).
                #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
                let small = crate::webjobs::is_small_device();
                #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
                let small = false;
                if small
                    && ui
                        .add_enabled(
                            has_cmd,
                            egui::Button::new(egui::RichText::new(deep_label()).strong())
                                .fill(ui.visuals().selection.bg_fill),
                        )
                        .on_hover_text(deep_hover())
                        .clicked()
                {
                    self.opt.deep_next = true;
                    self.start_opt(false, Effort::THOROUGH);
                    self.opt.deep_next = false;
                }
                if ui
                    .add_enabled(has_cmd, egui::Button::new(quick_label()))
                    .on_hover_text(QUICK_HOVER)
                    .clicked()
                {
                    self.start_opt(false, Effort::QUICK);
                }
                if ui
                    .add_enabled(has_cmd, egui::Button::new(thorough_label()))
                    .on_hover_text(THOROUGH_HOVER)
                    .clicked()
                {
                    self.start_opt(false, Effort::THOROUGH);
                }
                if !small && ui
                    .add_enabled(has_cmd, egui::Button::new(deep_label()))
                    .on_hover_text(deep_hover())
                    .clicked()
                {
                    self.opt.deep_next = true;
                    self.start_opt(false, Effort::THOROUGH);
                    self.opt.deep_next = false;
                }
                if ui
                    .add_enabled(has_cmd, egui::Button::new("Test Public Pool claims"))
                    .on_hover_text("Plays every Public Pool card in your colours in your deck (update the list on the Picks & trades page)")
                    .clicked()
                {
                    self.start_opt(true, Effort::QUICK);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Not claimable (ghost listings):").on_hover_text(
                "Cards Mana Mixer still lists in the trade pool after someone took them (e.g. as a Shop purchase). Claim tests and Picks & trades skip them.",
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.opt.unavailable_text)
                    .hint_text("card name")
                    .desired_width(200.0),
            );
            if ui.button("Mark not claimable").clicked() {
                let q = self.opt.unavailable_text.trim().to_string();
                match self.db.get(&q).map(|c| c.name.clone()) {
                    Some(name) => match crate::upgrades::mark_unavailable(&self.data_dir, &name) {
                        Ok(()) => {
                            self.public_pool = crate::upgrades::load_public_pool(&self.data_dir);
                            self.status = format!("{} marked not claimable.", name);
                            self.opt.unavailable_text.clear();
                        }
                        Err(e) => self.status = format!("Couldn't save: {}", e),
                    },
                    None => self.status = format!("Not a card: {}", q),
                }
            }
            let gone = crate::upgrades::unavailable(&self.data_dir);
            if !gone.is_empty() {
                ui.label(RichText::new(gone.join(", ")).small().weak());
            }
        });
        ui.separator();
        ScrollArea::vertical()
            .id_salt("opt_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(r) = &self.opt.report {
                    if r.final_gain.is_some() && r.start == self.deck {
                        let clear = r.final_gain.is_some_and(|g| g.score.z() >= 2.0);
                        let label = if clear {
                            "Use the optimised deck"
                        } else {
                            "Use the optimised deck anyway (not clearly better)"
                        };
                        if ui.button(label).clicked() {
                            let mut d = r.best.clone();
                            d.name = self.deck.name.clone();
                            acts.push(Action::ApplyDeck(
                                d,
                                "Switched to the optimised deck. Undo goes back.".into(),
                            ));
                        }
                    }
                    show_opt_report(ui, r);
                    ui.separator();
                }
                if let Some(c) = &self.opt.claims {
                    show_claims(ui, c);
                }
                if self.opt.report.is_none() && self.opt.claims.is_none() {
                    ui.label(RichText::new("No results yet. Optimise races whole-deck builds and single swaps against your deck; Deep optimise is slower and learns what each card is worth in this deck; Test Public Pool claims ranks what you could claim. Your deck only changes if you apply a result.").weak());
                }
            });
    }
}

const GOOD: egui::Color32 = egui::Color32::from_rgb(130, 220, 140);
const BAD: egui::Color32 = egui::Color32::from_rgb(255, 130, 110);

/// "+2.2 ± 0.4", green when clearly better (2+ standard errors), red when clearly worse.
fn gain_text(m: &crate::playtest::lab::Measure) -> RichText {
    let t = RichText::new(format!("{:+.1} ± {:.1}", m.gain * 100.0, m.stderr * 100.0)).monospace();
    if m.z() >= 2.0 {
        t.color(GOOD).strong()
    } else if m.z() <= -2.0 {
        t.color(BAD)
    } else {
        t
    }
}

fn show_opt_report(ui: &mut Ui, r: &OptReport) {
    super::home::card(ui, "Optimiser result", |ui| {
        ui.label(
            RichText::new(if r.table_decks > 0 {
                format!(
                    "Played against your next table ({} decks, {:.0}% of the score) and a peer field (decks about as strong as yours). Numbers are win-rate points; green = clearly better.",
                    r.table_decks,
                    r.table_weight * 100.0
                )
            } else {
                "Played against a peer field (decks about as strong as yours). Numbers are win-rate points; green = clearly better.".to_string()
            })
            .small()
            .weak(),
        );
        match &r.final_gain {
            None => {
                ui.label(RichText::new("No change held up on fresh games: your deck is already the strongest found.").color(GOOD));
            }
            Some(g) => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Optimised deck vs yours, on fresh games:").strong());
                    ui.label(gain_text(&g.score).size(16.0));
                    if let Some(t) = &g.table {
                        ui.label(RichText::new("your table").weak());
                        ui.label(gain_text(t));
                    }
                    if let Some(l) = &g.league {
                        ui.label(RichText::new("league").weak());
                        ui.label(gain_text(l));
                    }
                });
                ui.label(if g.score.z() >= 2.0 {
                    RichText::new("Clearly better: worth playing.").color(GOOD)
                } else if g.score.gain > 0.0 {
                    RichText::new(
                        "Better on these games but within noise: the gain may be small or none.",
                    )
                } else {
                    RichText::new("Not better on fresh games: keep your deck.").color(BAD)
                });
                ui.add_space(6.0);
                let (mut adds, mut cuts) = (Vec::new(), Vec::new());
                let names: std::collections::BTreeSet<&String> =
                    r.start.cards.keys().chain(r.best.cards.keys()).collect();
                for n in names {
                    let (a, b) = (r.start.count_of(n), r.best.count_of(n));
                    if b > a {
                        adds.push(format!("{} {}", b - a, n));
                    } else if a > b {
                        cuts.push(format!("{} {}", a - b, n));
                    }
                }
                ui.columns(2, |cols| {
                    cols[0].label(RichText::new("In").strong().color(GOOD));
                    for a in &adds {
                        cols[0].label(format!("+ {}", a));
                    }
                    cols[1].label(RichText::new("Out").strong().color(BAD));
                    for c in &cuts {
                        cols[1].label(format!("- {}", c));
                    }
                });
            }
        }
        if !r.steps.is_empty() {
            ui.add_space(6.0);
            ui.label(
                RichText::new("How it got there (each step measured on games that didn't pick it)")
                    .strong(),
            );
            // Rows, not a grid: a grid column squeezed the description into a narrow strip.
            for st in &r.steps {
                ui.horizontal_top(|ui| {
                    ui.label(gain_text(&st.gain));
                    ui.add(egui::Label::new(st.what.as_str()).wrap());
                });
            }
        }
        for n in &r.notes {
            ui.label(RichText::new(n).small().weak());
        }
    });
}

fn show_claims(ui: &mut Ui, c: &ClaimReport) {
    super::home::card(ui, "Claims tested in your deck", |ui| {
        ui.label(
            RichText::new(format!(
                "{} cards played in your deck in place of the card shown ({} skipped: off-colour, unclaimable or already in). Gain = win-rate points over your deck; the top rows were measured again on fresh games.",
                c.tested, c.skipped
            ))
            .small()
            .weak(),
        );
        egui::Grid::new("claims_grid")
            .striped(true)
            .min_col_width(40.0)
            .show(ui, |ui| {
                for h in ["Gain", "Card", "Cost", "Replaces", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for cl in c.claims.iter().take(30) {
                    let m = cl.confirmed.unwrap_or(cl.screened);
                    ui.label(gain_text(&m));
                    ui.label(cl.card.as_str());
                    ui.label(if cl.vp == 0 {
                        "shop/tree".to_string()
                    } else {
                        format!("{} VP", cl.vp)
                    });
                    ui.label(RichText::new(cl.cut.as_str()).weak());
                    ui.label(
                        RichText::new(if cl.confirmed.is_some() {
                            "confirmed"
                        } else {
                            "screened only"
                        })
                        .small()
                        .weak(),
                    );
                    ui.end_row();
                }
            });
    });
}

/// "N s" for the first minute, then "N min" (time so far).
fn minutes_elapsed(secs: f32) -> String {
    if secs < 60.0 {
        format!("{secs:.0} s")
    } else {
        format!("{} min", (secs / 60.0) as u32)
    }
}

/// "N min" or "H h M min".
fn minutes(secs: f32) -> String {
    let m = (secs / 60.0).ceil() as u32;
    if m < 60 {
        format!("{m} min")
    } else {
        format!("{} h {} min", m / 60, m % 60)
    }
}

/// The Deep optimise plan here: the full plan, or on the web on a phone or low-memory
/// device the small one.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
fn deep_plan() -> (crate::interact::Plan, usize) {
    // A sized-down plan for checks (browser storage `clo-deep-plan` = "variants,games,confirm").
    let check = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item("clo-deep-plan").ok().flatten())
        .map(|v| {
            v.split(',')
                .filter_map(|x| x.trim().parse::<u32>().ok())
                .collect::<Vec<u32>>()
        })
        .filter(|v| v.len() == 3);
    if let Some(v) = check {
        let plan = crate::interact::Plan {
            variants: v[0] as usize,
            games: v[1],
            confirm_games: v[2],
            ..crate::interact::Plan::default()
        };
        return (plan, 1);
    }
    if crate::webjobs::is_small_device() {
        (
            crate::interact::Plan::small(),
            crate::interact::SMALL_ROUNDS,
        )
    } else {
        (crate::interact::Plan::default(), crate::interact::ROUNDS)
    }
}

// On the web the optimiser plays a 4-core desktop's games (`lab::budget_games`) at browser
// speed, split over the workers: slower than the desktop, more so on a phone.
fn quick_label() -> &'static str {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    return if crate::webjobs::is_small_device() {
        "Quick check (mostly confirms the build; about 15 min)"
    } else {
        "Optimise deck (quick, mostly confirms the build; about 7 min)"
    };
    #[allow(unreachable_code)]
    "Optimise deck (quick, mostly confirms the build; about 4 min)"
}

fn thorough_label() -> &'static str {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    return if crate::webjobs::is_small_device() {
        "Optimise thoroughly (about +1; about 45 min, keep the screen on)"
    } else {
        "Optimise thoroughly (about +1; about 25 min)"
    };
    #[allow(unreachable_code)]
    "Optimise thoroughly (about +1; up to 20 min)"
}
/// The web version: the optimiser's games are split over the workers and it plays a 4-core
/// desktop's games (the same deck), at browser speed.
const WEB: bool = cfg!(target_arch = "wasm32");
// Gains: held-out opponents over the app's refined auto-build, 7 commanders x 8 seeds at the
// web budget (research/interaction/WEB_QUICK_PLAN.md): measured quick +0.17 (changed 4 of 56
// decks; rounds down to 0, so the label says small, under +0.5) and thorough +1.47 (95% CI
// +0.9 to +2.0; label "about +1", rounded down per the pre-registered rule).
const QUICK_HOVER: &str = if WEB {
    "Races whole-deck builds against yours, then searches single swaps, and checks the result on fresh games. On a refined auto-build it rarely finds a change that holds (a small gain, under +0.5 win-rate points on average); thorough (about +1) or Deep optimise (about +1, smaller plan) find more. In a browser it plays the same games as a 4-core desktop (the same result), split over the page's workers: about 7 min in a desktop browser, a phone likely 10-20 min. Keep the page open and the screen on; the bar shows the time left."
} else {
    "Races whole-deck builds against yours, then searches single swaps, and checks the result on fresh games. On a refined auto-build it rarely finds a change that holds (a small gain, under +0.5 win-rate points on average); thorough finds more (about +1)."
};
const THOROUGH_HOVER: &str = if WEB {
    "Races whole-deck builds against yours, then searches single swaps over up to 4 rounds, and checks the result on fresh games. On average about +1 win-rate point over a refined auto-build. In a browser it plays the same games as a 4-core desktop (the same result), split over the page's workers: about 25 min in a desktop browser, a phone likely 35-70 min. Keep the page open and the screen on; the bar shows the time left."
} else {
    "Races whole-deck builds against yours, then searches single swaps over up to 4 rounds, and checks the result on fresh games. On average about +1 win-rate point over a refined auto-build."
};

fn deep_label() -> &'static str {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    if crate::webjobs::is_small_device() {
        return "Recommended here: Deep optimise (about +1, smaller plan; keep the screen on)";
    }
    if WEB {
        return "Deep optimise (card values in this deck; the bar shows the time left)";
    }
    "Deep optimise (card values in this deck, about 1 h)"
}

fn deep_hover() -> &'static str {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    if crate::webjobs::is_small_device() {
        return "Plays random versions of this deck, learns what each card is worth in it, and keeps only the swaps that hold on fresh games. On this device it runs a smaller plan (about a fifth of the games): on average it adds about +1 win-rate point over an auto-build with refine (the full plan about +2). In a desktop browser the small plan took about 8 min (a phone likely 12-25 min). Keep this page open and the screen on: a phone pauses a page in the background. The bar shows the time left.";
    }
    if WEB {
        return "Plays hundreds of random versions of this deck, learns what each card is worth in it, and keeps only the swaps that hold on fresh games. On average about +2 win-rate points over an auto-build with refine. In a browser on 4 cores each of its 2 rounds took about 22.5 min, plus a final check. Keep the page open and the screen on; the bar shows the time left.";
    }
    "Plays hundreds of random versions of this deck, learns what each card is worth in it, and keeps only the swaps that hold on fresh games. On average about +2 win-rate points over an auto-build with refine. About 1 hour on 4 cores (up to 1.5 h); the bar shows the time left."
}
