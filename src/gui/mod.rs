//! The windowed app: a deck builder with rendered cards, plus league tools
//! (commanders, draft helper, trades & VP, stats, season rules, collection).

use eframe::egui;
mod arch_tab;
mod cards;
mod home;
mod images;
mod lab_extra;
mod night;
mod opponents;
mod optimize_view;
mod play;
mod table_view;
mod token_art;

use crate::analysis::{self, SimResult, curve_label};
use crate::card::{BASIC_FOR_COLOR, COLORS, Card, ColorSet, Role};
use crate::db::{CardDb, Collection, Lookup, Rules};
use crate::deck::{Deck, PIPER, Severity};
use crate::league;
use crate::paths;
use cards::{CardLook, card_size, card_widget, cost_widget, identity_dots, paint_card};
use egui::{
    Align, Color32, CornerRadius, FontId, Layout, Panel, RichText, ScrollArea, Sense, Stroke,
    TextureHandle, Ui, Vec2, pos2, vec2,
};
use images::ImageCache;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The web build: runs the app in the page's `<canvas id="app">`, on the in-memory data
/// folder (`paths::web_data_dir`).
/// At most this many card images are downloaded up front (Scryfall's "normal" scans are
/// about 60-100 KB, so roughly 100 MB on a phone). It bounds the start-up download only:
/// images opened later are cached too.
const PREFETCH_MAX: usize = 1200;

#[cfg(target_arch = "wasm32")]
pub fn start_web() {
    use wasm_bindgen::JsCast;
    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("app"))
        .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        .expect("the page has a <canvas id=\"app\">");
    let data_dir = crate::paths::web_data_dir();
    wasm_bindgen_futures::spawn_local(async move {
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| Ok(Box::new(GuiApp::new(cc, data_dir)))),
            )
            .await;
        if let Err(e) = started {
            web_sys::console::error_1(&e);
            // Say so on the page (`cloStartFailed` in web/index.html) instead of a blank screen;
            // the usual cause is a browser with WebGL turned off.
            let detail = e.as_string().unwrap_or_else(|| format!("{:?}", e));
            let global = js_sys::global();
            if let Ok(f) = js_sys::Reflect::get(&global, &"cloStartFailed".into())
                .and_then(|f| f.dyn_into::<js_sys::Function>())
            {
                let _ = f.call1(&global, &detail.into());
            }
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn run(data_dir: PathBuf) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(concat!("Commander League Deck Optimizer ", env!("CARGO_PKG_VERSION")))
            .with_inner_size([1500.0, 920.0])
            .with_min_inner_size([1000.0, 640.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Commander League Deck Optimizer",
        options,
        Box::new(move |cc| Ok(Box::new(GuiApp::new(cc, data_dir)))),
    )
    .map_err(|e| e.to_string())
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Home,
    Build,
    Lab,
    Commanders,
    Draft,
    Trade,
    Upgrades,
    Stats,
    Night,
    Season,
    Collection,
    Play,
    Archetypes,
}

/// Navigation: sections across the top, each with its pages underneath.
const GROUPS: [(&str, &[(Tab, &str)]); 5] = [
    ("Home", &[(Tab::Home, "Home")]),
    (
        "Deck",
        &[
            (Tab::Build, "Builder"),
            (Tab::Stats, "Stats & mana"),
            (Tab::Commanders, "Commanders"),
            (Tab::Archetypes, "Archetypes"),
        ],
    ),
    (
        "Playtest",
        &[(Tab::Lab, "Lab & optimiser"), (Tab::Play, "Play a game")],
    ),
    (
        "League",
        &[
            (Tab::Trade, "Trades & VP"),
            (Tab::Upgrades, "Upgrades"),
            (Tab::Draft, "Draft helper"),
            (Tab::Night, "Game night"),
            (Tab::Season, "Season, table & game log"),
        ],
    ),
    ("My pool", &[(Tab::Collection, "My pool")]),
];

/// A phone's row of buttons that stays one row however many there are: it scrolls sideways.
fn scroll_row(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui(size, |ui| {
        ScrollArea::horizontal().id_salt(id).show(ui, |ui| {
            ui.horizontal(add);
        });
    });
}

/// What is different in the web version.
#[cfg(target_arch = "wasm32")]
const WEB_NOTE: &str = "The web version runs long jobs (Lab, card power, optimiser) on background \
    workers: they take longer than in the desktop app, and a phone pauses them when the screen \
    turns off. Card images come from Scryfall and are kept in this browser; EDHREC and \
    Playgroup.gg ratings are desktop-only. Your pool, decks and settings are kept in this browser.";

#[allow(dead_code)]
const TABS: [(Tab, &str); 12] = [
    (Tab::Build, "Deck Builder"),
    (Tab::Lab, "Playtest Lab"),
    (Tab::Play, "Play"),
    (Tab::Commanders, "Commanders"),
    (Tab::Archetypes, "Archetypes"),
    (Tab::Draft, "Draft Helper"),
    (Tab::Trade, "Trades & VP"),
    (Tab::Upgrades, "Upgrades"),
    (Tab::Stats, "Stats & Playtest"),
    (Tab::Night, "Game night"),
    (Tab::Season, "Season & Rules"),
    (Tab::Collection, "My Pool"),
];

#[derive(Clone, Copy, PartialEq)]
enum SortBy {
    Type,
    ManaValue,
    Name,
    Score,
}

const TYPE_FILTERS: [&str; 8] = [
    "All types",
    "Creature",
    "Instant",
    "Sorcery",
    "Artifact",
    "Enchantment",
    "Land",
    "Legendary",
];

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    real_images: bool,
    card_width: f32,
    visual_deck: bool,
    /// Show a big, readable copy of a card while the mouse rests on it.
    hover_zoom: bool,
    zoom_width: f32,
    /// How much each part of the commander ranking counts.
    weights: crate::ranking::Weights,
    /// Playtest lab run started when a commander is chosen or a deck auto-built.
    lab_auto: LabAuto,
    /// Who the playtest lab plays against.
    lab_target: LabTarget,
    /// Size of everything on screen (1.0 = normal). Ctrl + / Ctrl - change it too.
    text_scale: f32,
    /// Brighter secondary text, for readability.
    high_contrast: bool,
    /// Deck columns grouped by what the cards do (locks, answers...) instead of mana value.
    group_by_job: bool,
    /// After an auto-build, refine the deck by playtests in the background and apply the
    /// result when it clearly wins (the second stage of auto-build).
    refine_auto: bool,
    /// The play-by-hand options last used (stops, auto-pay), kept between sessions.
    play_opts: crate::playtest::human::PlayOptions,
    /// Play a game: stop at every step you could act in, also the ones that seldom matter
    /// (your own upkeep, an opponent's draw step...).
    play_every_step: bool,
}

/// The opponents the playtest lab plays against.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum LabTarget {
    /// The simulated league's decks.
    League,
    /// The real opponents ticked as at the next table (My table).
    Table,
    /// One lab against each, reported apart.
    Both,
}

impl LabTarget {
    fn label(self) -> &'static str {
        match self {
            LabTarget::League => "peer field",
            LabTarget::Table => "my next table",
            LabTarget::Both => "both (reported apart)",
        }
    }

    fn league(self) -> bool {
        self != LabTarget::Table
    }

    fn table(self) -> bool {
        self != LabTarget::League
    }
}

/// The browser build (web preview).
const WEB: bool = cfg!(all(target_arch = "wasm32", target_os = "unknown"));

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum LabAuto {
    Off,
    Quick,
    Thorough,
}

impl LabAuto {
    fn effort(self) -> Option<crate::lab::Effort> {
        match self {
            LabAuto::Off => None,
            LabAuto::Quick => Some(crate::lab::Effort::QUICK),
            LabAuto::Thorough => Some(crate::lab::Effort::THOROUGH),
        }
    }

    fn label(self) -> &'static str {
        match self {
            LabAuto::Off => "nothing (run it by hand)",
            // The browser's workers are slower than the desktop app's threads: no time given.
            LabAuto::Quick if WEB => "a quick lab",
            LabAuto::Thorough if WEB => "a thorough lab",
            LabAuto::Quick => "a quick lab (up to about 3 minutes)",
            LabAuto::Thorough => "a thorough lab (up to about 20 minutes)",
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            real_images: true,
            card_width: 140.0,
            visual_deck: true,
            hover_zoom: true,
            zoom_width: 400.0,
            weights: crate::ranking::Weights::default(),
            // In the browser a Lab runs on one core: start it by hand there.
            lab_auto: if WEB { LabAuto::Off } else { LabAuto::Thorough },
            lab_target: LabTarget::League,
            text_scale: 1.0,
            high_contrast: false,
            group_by_job: false,
            refine_auto: true,
            play_opts: Default::default(),
            play_every_step: false,
        }
    }
}

/// Things the UI asks for while drawing; applied after the frame's widgets are laid out.
enum Action {
    Select(String),
    Add(String, u32),
    Remove(String, u32),
    SetCommander(String),
    SetPartner(Option<String>),
    PiperColor(char),
    AutoBuild(String, Option<char>),
    /// Build the commander's deck on a colour pack (its colours, e.g. "GU").
    BuildPack(String),
    Fill,
    ClearDeck,
    Undo,
    NewDeck,
    Save,
    Load(String),
    Session(u32),
    Own(String, i64),
    DraftAdd(String),
    DraftRemove(usize),
    DraftTook(String),
    Copy(String, &'static str),
    Simulate,
    NewHand,
    Draw,
    RulesChanged,
    /// Mana Mixer import: (list text, replace the whole pool?).
    Import(String, bool),
    /// Takes the pasted list out of the pool (trade-ins).
    RemoveList(String),
    /// Replace the deck (a playtest lab suggestion), with a status message.
    ApplyDeck(Deck, String),
    /// Put a card on the never-use list (true) or take it off (false).
    Avoid(String, bool),
    /// Put a card on the always-keep list (or take it off).
    Keep(String, bool),
    RunLab(crate::lab::Effort),
    StopLab,
    /// Measure every card's power by playtests (`true`: every league deck too).
    Measure(bool),
    StopMeasure,
    /// Auto-build archetype `ARCHETYPES[i]` around a commander.
    AutoBuildArch(usize, String),
    /// Start / stop the card synergy (package) test.
    RunSynergy,
    StopSynergy,
}

/// A playtest lab running on a background thread.
/// Card power being measured by playtests on a background thread.
struct MeasureJob {
    done: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    total: usize,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    rx: std::sync::mpsc::Receiver<Vec<crate::playtest::simvalues::Measurement>>,
    started: web_time::Instant,
}

struct LabJob {
    /// One lab per opponent set, run one after the other: (against my table?, progress).
    phases: Vec<(bool, std::sync::Arc<crate::lab::Progress>)>,
    /// (against my table?, the report or None when stopped).
    rx: std::sync::mpsc::Receiver<(bool, Option<crate::lab::LabReport>)>,
    /// Reports still to come.
    pending: usize,
    commander: String,
    started: web_time::Instant,
}

impl LabJob {
    fn fraction(&self) -> f32 {
        let n = self.phases.len().max(1) as f32;
        self.phases.iter().map(|(_, p)| p.fraction()).sum::<f32>() / n
    }

    /// The running phase's stage, with which opponents when there are two phases.
    fn stage(&self) -> String {
        let cur = self
            .phases
            .iter()
            .find(|(_, p)| p.fraction() < 1.0 && !p.stage().is_empty())
            .or(self.phases.last());
        match cur {
            Some((table, p)) if self.phases.len() > 1 => format!(
                "{} ({})",
                p.stage(),
                if *table { "my table" } else { "league" }
            ),
            Some((_, p)) => p.stage(),
            None => String::new(),
        }
    }

    fn cancel(&self) {
        for (_, p) in &self.phases {
            p.cancel();
        }
    }
}

/// A commander ranking being built on a background thread.
struct RankJob {
    done: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    total: usize,
    started: web_time::Instant,
    rx: std::sync::mpsc::Receiver<crate::ranking::Rankings>,
    key: String,
}

/// Results of the slower calculations, kept until the deck, pool or rules change
/// (`GuiApp::rev`), so redrawing the window stays cheap.
#[derive(Default)]
struct Memo {
    rev: u64,
    errors: Option<Vec<String>>,
    scores: Option<std::collections::HashMap<String, f32>>,
    suggestions: Option<Vec<(Card, f32, Vec<String>)>>,
    draft: Option<(Vec<String>, Vec<(Card, f32, f32, u32, Vec<String>)>)>,
    trade: Option<((u32, usize), Vec<(Card, u32, u32, String)>)>,
    weakest: Option<Vec<(String, f32)>>,
    upgrades: Option<Vec<crate::upgrades::Upgrade>>,
    /// Every archetype's fit for the pool and the deck (Archetypes tab).
    arch_rows: Option<Vec<arch_tab::ArchRow>>,
    /// The archetype the deck plays best: (index, closeness, fitting cards).
    best_arch: Option<Option<(usize, f32, usize)>>,
}

/// The ratings update button: the web version can only fetch Scryfall's tags.
const UPDATE_RATINGS: &str = if cfg!(target_arch = "wasm32") {
    "Update Scryfall tags"
} else {
    "Update ratings"
};

/// Below this width (in points) the layout switches to one column (phones).
const NARROW_WIDTH: f32 = 760.0;

pub struct GuiApp {
    /// Narrow screens: the builder shows the pool (true) or the deck.
    build_show_pool: bool,
    data_dir: PathBuf,
    db: CardDb,
    coll: Collection,
    rules: Rules,
    deck: Deck,
    history: Vec<Deck>,
    settings: Settings,
    images: ImageCache,
    tab: Tab,
    selected: Option<String>,
    status: String,
    // pool filters
    search: String,
    colors: [bool; 6],
    type_filter: usize,
    role_filter: Option<Role>,
    mv_max: u32,
    fits_only: bool,
    avail_only: bool,
    whole_set: bool,
    sort: SortBy,
    // other tabs
    deck_name: String,
    saved_decks: Vec<String>,
    draft_query: String,
    draft_pack: Vec<String>,
    coll_query: String,
    /// Pool browser set filter ("" = all sets).
    set_filter: String,
    import_text: String,
    /// The league's Public Pool (pasted from Mana Mixer), for the upgrade planner.
    public_pool: Collection,
    public_text: String,
    trade_target: u32,
    trade_need: usize,
    sim: Option<SimResult>,
    hand: Vec<String>,
    library: Vec<String>,
    ranking: Option<crate::ranking::Rankings>,
    ranking_key: String,
    rank_job: Option<RankJob>,
    lab_job: Option<LabJob>,
    measure_job: Option<MeasureJob>,
    /// The last playtest lab report.
    lab: Option<crate::lab::LabReport>,
    data_job: Option<std::sync::mpsc::Receiver<String>>,
    /// Next background update also re-checks Scryfall for new league cards.
    force_card_update: bool,
    error: Option<String>,
    /// Bumped whenever the deck, pool or rules change; invalidates `memo`.
    rev: u64,
    memo: Memo,
    /// The Play tab's game.
    play: play::PlayState,
    /// The control sizes in use: touch-sized on a phone-width screen (true), and how wide a
    /// hint may be.
    touch_style: Option<(bool, u32)>,
    /// The zoom last set here: any other value is the user's own Ctrl + / Ctrl -.
    zoom_set: f32,
    /// egui was told about the touch screen (`raw_input_hook`).
    #[cfg(target_arch = "wasm32")]
    touch_told: bool,
    /// The last playtest lab report against my next table.
    lab_table: Option<crate::lab::LabReport>,
    /// Show the table report (when both exist).
    lab_show_table: bool,
    /// Playtest Lab sub-view.
    lab_view: lab_extra::LabView,
    /// Measured card power list, the card synergy test.
    extra: lab_extra::ExtraState,
    opt: optimize_view::OptState,
    /// Trade planner: games won since the last round (5 VP each), the claims being
    /// considered, and the claim search box.
    trade_wins: u32,
    trade_claims: Vec<String>,
    trade_claim_query: String,
    home: home::HomeState,
    /// Archetypes tab.
    arch: arch_tab::ArchState,
    /// My table: the real opponents (data/table.json) and their editor.
    table: crate::table::Table,
    table_ui: table_view::TableUi,
    /// The real game being played (Game night).
    night: night::NightUi,
    /// How the simulator handles each card, computed when first shown.
    coverage: std::collections::HashMap<String, crate::playtest::coverage::CardCoverage>,
}

/// "45 s", "3 min".
fn fmt_secs(secs: f32) -> String {
    if secs < 90.0 {
        format!("{:.0} s", secs.max(1.0))
    } else {
        format!("{:.0} min", secs / 60.0)
    }
}

fn settings_path(dir: &std::path::Path) -> PathBuf {
    dir.join("settings.json")
}

/// Earlier versions saved images as data/images/msh-149.jpg; move them to the new
/// images folder under readable names so nothing is downloaded twice.
fn migrate_old_images(data_dir: &std::path::Path, images_dir: &std::path::Path, db: &CardDb) {
    let old = data_dir.join("images");
    if !crate::vfs::is_dir(&old) || old == images_dir {
        return;
    }
    let _ = crate::vfs::create_dir_all(images_dir);
    for c in &db.cards {
        let set = if c.set.is_empty() {
            "msh".to_string()
        } else {
            c.set.to_lowercase()
        };
        if let Some(n) = &c.collector_number {
            let from = old.join(format!("{}-{}.jpg", set, n));
            let to = images_dir.join(images::file_name(c));
            if crate::vfs::exists(&from) && !crate::vfs::exists(&to) {
                let _ = crate::vfs::rename(&from, &to);
            }
        }
    }
    let _ = crate::vfs::remove_dir(&old); // only succeeds if now empty
}

/// The stripe colour for a card's main job.
fn category_color(c: crate::cohesion::Category) -> Color32 {
    use crate::cohesion::Category::*;
    match c {
        Lock => Color32::from_rgb(150, 120, 235),
        Answer => Color32::from_rgb(225, 95, 95),
        Cards => Color32::from_rgb(90, 160, 240),
        Ramp => Color32::from_rgb(95, 200, 120),
        Threat => Color32::from_rgb(240, 200, 80),
        Filler => Color32::from_rgb(255, 140, 60),
        Land => Color32::from_gray(120),
    }
}

/// Secondary ("weak") text colour: the default dark-theme grey is dim at small sizes, so it
/// is lifted a little always, and to near-white in high-contrast mode.
fn apply_contrast(ctx: &egui::Context, high: bool) {
    ctx.global_style_mut(|s| {
        s.visuals.weak_text_color = Some(if high {
            Color32::from_gray(215)
        } else {
            Color32::from_gray(160)
        });
        if high {
            s.visuals.override_text_color = Some(Color32::from_gray(245));
        } else {
            s.visuals.override_text_color = None;
        }
    });
}

impl GuiApp {
    fn new(cc: &eframe::CreationContext<'_>, data_dir: PathBuf) -> GuiApp {
        let ctx = &cc.egui_ctx;
        let public_pool = crate::upgrades::load_public_pool(&data_dir);
        // Always dark: the card colours and text are designed for it, whatever the OS theme.
        ctx.set_theme(egui::ThemePreference::Dark);
        ctx.global_style_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(10.0, 5.0);
            // A calmer look: rounded controls, a slightly blue-black ground, soft separators,
            // and one accent (gold for where you are, blue-violet for what's selected).
            let r = CornerRadius::same(7);
            for w in [
                &mut s.visuals.widgets.noninteractive,
                &mut s.visuals.widgets.inactive,
                &mut s.visuals.widgets.hovered,
                &mut s.visuals.widgets.active,
                &mut s.visuals.widgets.open,
            ] {
                w.corner_radius = r;
            }
            s.visuals.panel_fill = Color32::from_rgb(24, 25, 30);
            s.visuals.window_fill = Color32::from_rgb(30, 31, 38);
            s.visuals.extreme_bg_color = Color32::from_rgb(16, 17, 21);
            s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(46, 48, 58);
            s.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(62, 65, 80);
            s.visuals.widgets.noninteractive.bg_stroke =
                Stroke::new(1.0, Color32::from_rgb(48, 50, 60));
            s.visuals.selection.bg_fill = Color32::from_rgb(58, 74, 140);
            s.visuals.window_corner_radius = CornerRadius::same(10);
            s.visuals.menu_corner_radius = CornerRadius::same(8);
            // Hover zoom: appear quickly once the mouse rests, and allow a big card.
            s.interaction.tooltip_delay = 0.25;
            s.interaction.show_tooltips_only_when_still = true;
            s.spacing.tooltip_width = 720.0;
            for (style, id) in s.text_styles.iter_mut() {
                id.size = match style {
                    egui::TextStyle::Heading => 20.0,
                    // 12, not 11: the smallest text is notes people do need to read.
                    egui::TextStyle::Small => 12.0,
                    _ => 14.0,
                };
            }
        });
        let mut settings: Settings = crate::vfs::read_to_string(settings_path(&data_dir))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        settings.weights.replace_old_defaults();
        settings.text_scale = settings.text_scale.clamp(0.8, 1.8);
        ctx.set_zoom_factor(settings.text_scale);
        apply_contrast(ctx, settings.high_contrast);
        let mut error = None;
        let mut db = CardDb::load(&data_dir.join("cards.json")).unwrap_or_else(|e| {
            error = Some(e);
            CardDb::new(Vec::new())
        });
        db.attach_ratings(&data_dir);
        let coll = Collection::load(&data_dir.join("collection.txt")).unwrap_or_else(|e| {
            error = Some(e);
            Collection::new(data_dir.join("collection.txt"), Default::default())
        });
        // rules.json (moved on past a session that has passed), or on a first run the next
        // league session's rules.
        let rules = league::app_rules_live(&data_dir);
        let current = paths::decks_dir(&data_dir).join("_current.txt");
        let deck = Deck::load(&current, &db).unwrap_or_else(|_| Deck::new("my deck"));
        let welcome: String = match &deck.commander {
            Some(c) => format!(
                "Welcome back - your {} deck is open. Click any card to inspect it.",
                c
            ),
            None => {
                "Welcome! Pick a commander on the Commanders tab, or click any card to inspect it."
                    .into()
            }
        };
        let deck_name = if deck.name == "_current" {
            "my deck".into()
        } else {
            deck.name.clone()
        };
        let images_dir = paths::images_dir(&data_dir);
        migrate_old_images(&data_dir, &images_dir, &db);
        let images = ImageCache::new(&images_dir, ctx, settings.real_images);
        let mut app = GuiApp {
            build_show_pool: false,
            data_dir,
            db,
            coll,
            rules,
            deck,
            history: Vec::new(),
            settings,
            images,
            tab: Tab::Home,
            home: Default::default(),
            selected: None,
            status: welcome,
            search: String::new(),
            colors: [false; 6],
            type_filter: 0,
            role_filter: None,
            mv_max: 7,
            fits_only: true,
            avail_only: false,
            whole_set: false,
            sort: SortBy::Type,
            deck_name,
            saved_decks: Vec::new(),
            draft_query: String::new(),
            draft_pack: Vec::new(),
            coll_query: String::new(),
            set_filter: String::new(),
            import_text: String::new(),
            public_pool,
            public_text: String::new(),
            trade_target: 10,
            trade_need: 0,
            sim: None,
            hand: Vec::new(),
            library: Vec::new(),
            ranking: None,
            ranking_key: String::new(),
            rank_job: None,
            lab_job: None,
            measure_job: None,
            lab: None,
            data_job: None,
            force_card_update: false,
            error,
            rev: 1,
            memo: Memo::default(),
            play: Default::default(),
            touch_style: None,
            zoom_set: ctx.zoom_factor(),
            #[cfg(target_arch = "wasm32")]
            touch_told: false,
            lab_table: None,
            lab_show_table: false,
            lab_view: Default::default(),
            extra: Default::default(),
            opt: Default::default(),
            trade_wins: 0,
            trade_claims: Vec::new(),
            trade_claim_query: String::new(),
            arch: Default::default(),
            table: crate::table::Table::default(),
            table_ui: Default::default(),
            night: Default::default(),
            coverage: Default::default(),
        };
        app.table = crate::table::Table::load(&app.data_dir);
        app.deck.name = app.deck_name.clone();
        app.refresh_saved_decks();
        if app.coll.total() == 0 {
            app.tab = Tab::Collection;
            app.status = "Your pool is empty - drag your Mana Mixer file onto this window or paste it into the import box (Ctrl+V), or add cards one by one.".into();
        }
        // Ratings are downloaded once, on first launch; after that only when you ask
        // (Settings > Update ratings), so the sites aren't hit repeatedly.
        let stamp = app.data_dir.join("ratings_downloaded.txt");
        if !crate::vfs::exists(&stamp) {
            let _ = crate::vfs::write(&stamp, crate::ratings::today());
            app.start_data_download();
        }
        if app.settings.real_images {
            // Fetch the images for everything you own and the open deck up front (cached
            // ones load from disk, or on the web from the browser's cache), so they are
            // there offline.
            // The open deck first (it's what you look at), then the rest of the pool.
            let mut names: Vec<&String> = app.deck.cards.keys().collect();
            names.extend(app.coll.counts.keys().filter(|n| !app.deck.cards.contains_key(*n)));
            let owned: Vec<Card> = names
                .into_iter()
                .filter_map(|n| app.db.get(n).cloned())
                .take(PREFETCH_MAX)
                .collect();
            app.images.prefetch(owned.iter());
        }
        app.play.opts = app.settings.play_opts.clone();
        // A real game was going when the app closed (or the phone dropped the page): back to it.
        app.night = night::NightUi::load(&app.data_dir);
        if app.night.game.playing() {
            app.tab = Tab::Night;
        }
        app
    }

    fn save_settings(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.settings) {
            let _ = crate::vfs::write(settings_path(&self.data_dir), json);
        }
    }

    fn refresh_saved_decks(&mut self) {
        let dir = paths::decks_dir(&self.data_dir);
        self.saved_decks = crate::vfs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| n.ends_with(".txt") && !n.starts_with('_'))
                    .map(|n| n.trim_end_matches(".txt").to_string())
                    .collect()
            })
            .unwrap_or_default();
        self.saved_decks.sort();
    }

    fn autosave(&self) {
        let _ = self
            .deck
            .save(&paths::decks_dir(&self.data_dir).join("_current.txt"));
    }

    fn card(&self, name: &str) -> Option<&Card> {
        self.db.get(name)
    }

    fn available(&self, card: &Card) -> u32 {
        analysis::available(card, &self.deck, &self.coll, &self.rules)
    }

    fn fits(&self, card: &Card) -> bool {
        match self.deck.identity(&self.db) {
            Some(id) if self.rules.enforce_color_identity => card.identity().is_subset_of(id),
            _ => true,
        }
    }

    /// Full-resolution image (or the thumbnail while it loads) for big views.
    fn full_texture(&mut self, card: &Card) -> Option<TextureHandle> {
        if self.settings.real_images {
            self.images.full(card)
        } else {
            None
        }
    }

    /// Draws a card: the official image when available (loaded only once it's on
    /// screen), otherwise a drawn card face; plus the hover zoom.
    fn show_card(&mut self, ui: &mut Ui, look: CardLook) -> egui::Response {
        self.show_card_noted(ui, look, None)
    }

    fn show_card_noted(
        &mut self,
        ui: &mut Ui,
        look: CardLook,
        note: Option<String>,
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(card_size(look.width), Sense::click());
        let card = look.card;
        if ui.is_rect_visible(rect) {
            let tex = if self.settings.real_images {
                self.images.thumb(card)
            } else {
                None
            };
            paint_card(
                ui,
                rect,
                &CardLook {
                    image: tex.as_ref(),
                    ..look
                },
                resp.hovered(),
            );
        }
        self.with_zoom(resp, card, note)
    }

    /// While the mouse rests on a card, shows a large readable copy next to the pointer.
    fn with_zoom(
        &mut self,
        resp: egui::Response,
        card: &Card,
        note: Option<String>,
    ) -> egui::Response {
        if !self.settings.hover_zoom {
            return match note {
                Some(n) => resp.on_hover_text(n),
                None => resp,
            };
        }
        if !resp.hovered() {
            return resp;
        }
        let tex = self.full_texture(card);
        let w = self.settings.zoom_width;
        let power = lab_extra::power_line(&self.db, &card.name);
        resp.on_hover_ui_at_pointer(|ui| {
            card_widget(
                ui,
                CardLook {
                    card,
                    width: w,
                    image: tex.as_ref(),
                    badge: None,
                    dimmed: false,
                    selected: false,
                },
            );
            if let Some(n) = &note {
                ui.label(RichText::new(n).small());
            }
            if let Some(p) = &power {
                ui.label(RichText::new(p).small());
            }
        })
    }

    // ------------------------------------------------------------------ actions

    fn apply(&mut self, actions: Vec<Action>, ctx: &egui::Context) {
        let changes_data = actions.iter().any(|a| {
            !matches!(
                a,
                Action::Select(_)
                    | Action::RunSynergy
                    | Action::StopSynergy
                    | Action::Copy(..)
                    | Action::Simulate
                    | Action::NewHand
                    | Action::Draw
                    | Action::DraftAdd(_)
                    | Action::DraftRemove(_)
            )
        });
        if changes_data {
            self.rev += 1;
        }
        let commander_before = self.deck.commander.clone();
        let mut chose_commander = false;
        let mut auto_built = false;
        for a in actions {
            let before = self.deck.clone();
            match a {
                Action::Select(n) => self.selected = Some(n),
                Action::Add(n, k) => self.add(&n, k),
                Action::Remove(n, k) => {
                    let took = self.deck.remove(&n, k);
                    if took > 0 {
                        self.status = format!("Removed {} x {}.", took, n);
                    }
                }
                Action::SetCommander(n) => {
                    self.set_commander(&n);
                    chose_commander |= self.deck.commander != commander_before;
                }
                Action::SetPartner(p) => {
                    match &p {
                        Some(name) if name == PIPER => {
                            let mono = self
                                .deck
                                .commander
                                .as_ref()
                                .and_then(|c| self.db.get(c))
                                .map(|c| c.identity().count() == 1)
                                .unwrap_or(false);
                            if !mono {
                                self.status =
                                    "The Prismatic Piper can only join a mono-colour commander."
                                        .into();
                                continue;
                            }
                        }
                        Some(name) => {
                            let ok = self
                                .db
                                .get(name)
                                .map(|c| c.oracle_text.contains("Partner"))
                                .unwrap_or(false);
                            if !ok {
                                self.status = format!("{} doesn't have Partner.", name);
                                continue;
                            }
                        }
                        None => self.deck.piper_color = None,
                    }
                    if let Some(name) = &p {
                        self.deck.remove(name, 1);
                    }
                    self.deck.partner = p;
                }
                Action::PiperColor(c) => {
                    self.deck.partner = Some(PIPER.into());
                    self.deck.piper_color = Some(c);
                    self.status = format!(
                        "The Prismatic Piper adds {}. Deck colours: {}",
                        analysis::color_name(ColorSet::from_char(c).indices().next().unwrap_or(0)),
                        self.deck
                            .identity(&self.db)
                            .map(|i| i.to_string())
                            .unwrap_or_default()
                    );
                }
                Action::BuildPack(colors) => {
                    let cmd = self
                        .deck
                        .commander
                        .as_ref()
                        .and_then(|c| self.db.get(c))
                        .cloned();
                    let pack = crate::colorpacks::PACKS.iter().find(|p| p.colors == colors);
                    if let (Some(cmd), Some(pack)) = (cmd, pack) {
                        let mut d =
                            crate::colorpacks::build(pack, &cmd, &self.db, &self.coll, &self.rules);
                        d.name = self.deck.name.clone();
                        self.deck = d;
                        self.tab = Tab::Build;
                        self.status = format!(
                            "Built the {} pack. Press Undo to go back, or Optimise to race it against other builds.",
                            pack.name
                        );
                    }
                }
                Action::AutoBuild(n, piper) => {
                    auto_built = true;
                    if let Some(c) = self.db.get(&n).cloned() {
                        let (mut d, short, _) = crate::archetypes::autobuild(
                            &c,
                            &self.db,
                            &self.coll,
                            &self.rules,
                            None,
                            piper,
                        );
                        d.name = self.deck.name.clone();
                        self.deck = d;
                        self.tab = Tab::Build;
                        chose_commander = true;
                        self.status = if short > 0 {
                            format!(
                                "Built a deck around {} - your pool ran {} cards short, so extra basics fill the gap.",
                                n, short
                            )
                        } else {
                            format!(
                                "Built a full deck around {}. Tweak it, or press Undo to go back.",
                                n
                            )
                        };
                    }
                }
                Action::Fill => {
                    if self.deck.commander.is_none() {
                        self.status =
                            "Pick a commander first so I know which basic lands to add.".into();
                    } else {
                        let added = analysis::fill_basics(&mut self.deck, &self.db, &self.rules);
                        let parts: Vec<String> = (0..5)
                            .filter(|&i| added[i] > 0)
                            .map(|i| format!("{} {}", added[i], BASIC_FOR_COLOR[i]))
                            .collect();
                        self.status = if parts.is_empty() {
                            "The deck is already full.".into()
                        } else {
                            format!("Added {}.", parts.join(", "))
                        };
                    }
                }
                Action::ClearDeck => {
                    self.deck.cards.clear();
                    self.status = "Main deck emptied (commander kept). Undo brings it back.".into();
                }
                Action::Undo => match self.history.pop() {
                    Some(d) => {
                        self.deck = d;
                        self.deck_name = self.deck.name.clone();
                        self.status = "Undone.".into();
                        self.autosave();
                        continue;
                    }
                    None => self.status = "Nothing to undo.".into(),
                },
                Action::NewDeck => {
                    self.deck = Deck::new("new deck");
                    self.deck_name = "new deck".into();
                    self.status = "Started a new deck. Undo brings the old one back.".into();
                }
                Action::Save => {
                    let name: String = self
                        .deck_name
                        .trim()
                        .chars()
                        .map(|c| {
                            if c.is_alphanumeric() || c == ' ' || c == '-' {
                                c
                            } else {
                                '_'
                            }
                        })
                        .collect();
                    let name = if name.is_empty() {
                        "my deck".to_string()
                    } else {
                        name
                    };
                    let path = paths::decks_dir(&self.data_dir).join(format!("{}.txt", name));
                    self.deck.name = name.clone();
                    self.status = match self.deck.save(&path) {
                        Ok(()) => format!("Saved to {}", path.display()),
                        Err(e) => e,
                    };
                    self.refresh_saved_decks();
                }
                Action::Load(n) => {
                    let path = paths::decks_dir(&self.data_dir).join(format!("{}.txt", n));
                    match Deck::load(&path, &self.db) {
                        Ok(d) => {
                            self.deck = d;
                            self.deck_name = n.clone();
                            self.status = format!("Opened {}.", n);
                        }
                        Err(e) => self.status = e,
                    }
                }
                Action::Session(n) => {
                    if let Ok(s) = league::apply_session(&mut self.rules, n) {
                        let _ = self.rules.save(&self.data_dir.join("rules.json"));
                        let (size, single) = s.deck_rules();
                        self.status = format!(
                            "Building for Session {} ({}): {} cards including commander, {}.",
                            n,
                            s.date_label(),
                            size,
                            if single { "singleton" } else { "no singleton" }
                        );
                        self.sim = None;
                    }
                }
                Action::Keep(name, keep) => match self.rules.set_keep(&name, keep) {
                    Ok(()) => {
                        if keep {
                            // In the open deck now, if it's owned and fits.
                            let added = analysis::force_keeps(
                                &mut self.deck,
                                &self.db,
                                &self.coll,
                                &self.rules,
                            );
                            self.status = if added.iter().any(|a| *a == name) {
                                format!(
                                    "{} is always kept: added to this deck in place of its weakest card, and nothing will cut it.",
                                    name
                                )
                            } else {
                                format!(
                                    "{} is always kept: every build it fits includes it, and nothing will cut it.",
                                    name
                                )
                            };
                        } else {
                            self.status = format!("{} is no longer always kept.", name);
                        }
                    }
                    Err(e) => self.status = format!("Couldn't save the always-keep list: {}", e),
                },
                Action::Avoid(name, avoid) => match self.rules.set_avoid(&name, avoid) {
                    Ok(()) => {
                        if avoid {
                            let n = self.deck.count_of(&name);
                            if n > 0 {
                                self.deck.remove(&name, n);
                            }
                            self.status = format!(
                                "{} will never be used: no build, suggestion or playtest change adds it. Allow it again from Stats.",
                                name
                            );
                        } else {
                            self.status = format!("{} can be used again.", name);
                        }
                    }
                    Err(e) => self.status = format!("Couldn't save the never-use list: {}", e),
                },
                Action::RulesChanged => {
                    self.rules.session = 0;
                    let _ = self.rules.save(&self.data_dir.join("rules.json"));
                }
                Action::Own(n, delta) => match self.coll.adjust(&n, delta) {
                    Ok(now) => {
                        self.status = format!("Your pool now has {} x {}.", now, n);
                    }
                    Err(e) => self.status = e,
                },
                Action::Import(text, replace) => {
                    match league::import_pool(&text, replace, &self.db, &mut self.coll) {
                        Ok(r) => {
                            self.status = format!(
                                "{} {} cards ({} different).{}",
                                if replace { "Your pool is now" } else { "Added" },
                                r.cards,
                                r.distinct,
                                if r.unknown.is_empty() {
                                    String::new()
                                } else {
                                    format!(
                                        " Not in the card database (kept; try Settings > Update card database): {}",
                                        r.unknown.join(", ")
                                    )
                                }
                            );
                            self.import_text.clear();
                        }
                        Err(e) => self.status = e,
                    }
                }
                Action::RemoveList(text) => {
                    match league::remove_from_pool(&text, &self.db, &mut self.coll) {
                        Ok(r) => {
                            self.status = format!(
                                "Removed {} cards ({} different) from your pool.{}",
                                r.removed,
                                r.distinct,
                                if r.missing.is_empty() {
                                    String::new()
                                } else {
                                    format!(
                                        " Not in your pool (or fewer copies): {}",
                                        r.missing
                                            .iter()
                                            .map(|(n, k)| format!("{} {}", k, n))
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    )
                                }
                            );
                            self.import_text.clear();
                        }
                        Err(e) => self.status = e,
                    }
                }
                Action::DraftAdd(n) => {
                    self.draft_pack.push(n);
                    self.draft_query.clear();
                }
                Action::DraftRemove(i) => {
                    if i < self.draft_pack.len() {
                        self.draft_pack.remove(i);
                    }
                }
                Action::DraftTook(n) => {
                    let _ = self.coll.adjust(&n, 1);
                    if let Some(i) = self.draft_pack.iter().position(|x| *x == n) {
                        self.draft_pack.remove(i);
                    }
                    self.status = format!(
                        "Added {} to your pool. Clear the pack when it passes on.",
                        n
                    );
                }
                Action::Copy(text, what) => {
                    ctx.copy_text(text);
                    self.status = format!(
                        "Copied {} to the clipboard - paste it where you need it.",
                        what
                    );
                }
                Action::Simulate => {
                    let r = analysis::simulate(&self.deck, &self.db, 20000);
                    self.status = format!(
                        "Simulated 20,000 opening hands: {:.0}% are keepable.",
                        r.keepable * 100.0
                    );
                    self.sim = Some(r);
                }
                Action::NewHand => {
                    let mut lib: Vec<String> = analysis::library(&self.deck, &self.db)
                        .iter()
                        .map(|c| c.name.clone())
                        .collect();
                    analysis::Rng::seeded().shuffle(&mut lib);
                    self.hand = lib.drain(..7.min(lib.len())).collect();
                    self.library = lib;
                }
                Action::Draw => {
                    if !self.library.is_empty() {
                        let c = self.library.remove(0);
                        self.hand.push(c);
                    }
                }
                Action::ApplyDeck(mut d, msg) => {
                    d.name = self.deck.name.clone();
                    self.deck = d;
                    self.status = msg;
                }
                Action::RunLab(effort) => self.start_lab(effort),
                Action::Measure(league) => self.start_measure(league),
                Action::StopMeasure => {
                    if let Some(j) = self.measure_job.take() {
                        j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                Action::StopLab => {
                    self.stop_lab();
                    self.status = "Playtest lab stopped.".into();
                }
                Action::AutoBuildArch(i, n) => {
                    let arch = &crate::archetypes::ARCHETYPES[i];
                    if let Some(c) = self.db.get(&n).cloned() {
                        let (mut d, short) = crate::archetypes::autobuild_as(
                            arch,
                            &c,
                            &self.db,
                            &self.coll,
                            &self.rules,
                        );
                        d.name = self.deck.name.clone();
                        self.deck = d;
                        self.tab = Tab::Build;
                        chose_commander = true;
                        self.status = if short > 0 {
                            format!(
                                "Built a {} deck around {} - your pool ran {} cards short, so extra basics fill the gap. Undo goes back.",
                                arch.name, n, short
                            )
                        } else {
                            format!(
                                "Built a {} deck around {}. Tweak it, or press Undo to go back.",
                                arch.name, n
                            )
                        };
                    }
                }
                Action::RunSynergy => self.start_synergy(),
                Action::StopSynergy => self.stop_synergy(),
            }
            if self.deck != before {
                self.history.push(before);
                if self.history.len() > 200 {
                    self.history.remove(0);
                }
                self.autosave();
            }
        }
        // Choosing a commander (or auto-building) starts the playtest lab on that deck.
        // An auto-build's second stage: a playtest search on the draft, applied when it
        // clearly wins (the lab run would compete for the same cores, so it waits).
        if auto_built && self.settings.refine_auto && self.deck.commander.is_some() {
            self.stop_lab();
            self.start_refine();
        } else if chose_commander {
            match self.settings.lab_auto.effort() {
                Some(e) => self.start_lab(e),
                None => self.stop_lab(),
            }
        }
    }

    fn add(&mut self, name: &str, n: u32) {
        let Some(card) = self.db.get(name).cloned() else {
            return;
        };
        if !self.fits(&card) {
            self.status = format!(
                "{} is outside your commander's colours ({}).",
                name,
                self.deck
                    .identity(&self.db)
                    .map(|i| i.to_string())
                    .unwrap_or_default()
            );
            return;
        }
        let take = n.min(self.available(&card));
        if take == 0 {
            self.status = if self.rules.singleton && self.deck.used(name) > 0 {
                format!("Singleton is on: {} is already in the deck.", name)
            } else {
                format!("No copies of {} left in your pool.", name)
            };
            return;
        }
        self.deck.add(name, take);
        self.status = format!(
            "Added {} x {}. Deck: {}/{}",
            take,
            name,
            self.deck.total_count(&self.rules),
            self.rules.deck_size
        );
    }

    fn set_commander(&mut self, name: &str) {
        let Some(card) = self.db.get(name).cloned() else {
            return;
        };
        if !card.can_be_commander() {
            self.status = format!(
                "{} isn't a legendary creature, so it can't be a commander.",
                name
            );
            return;
        }
        if self.rules.enforce_collection && self.coll.owned(name) == 0 && name != PIPER {
            self.status = format!("You don't have {} in your pool.", name);
            return;
        }
        if self.deck.count_of(name) > 0 && self.coll.owned(name) <= self.deck.count_of(name) {
            self.deck.remove(name, 1);
        }
        self.deck.commander = Some(name.to_string());
        if self.deck.partner.as_deref() == Some(PIPER) && card.identity().count() != 1 {
            self.deck.partner = None;
            self.deck.piper_color = None;
        }
        self.status = format!("{} is your commander (colours {}).", name, card.identity());
    }

    // ------------------------------------------------------------------ chrome

    /// The saved decks, to open one.
    fn open_deck_menu(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        if self.saved_decks.is_empty() {
            ui.label("No saved decks yet.");
        }
        for n in self.saved_decks.clone() {
            if ui.button(&n).clicked() {
                acts.push(Action::Load(n));
                ui.close();
            }
        }
    }

    /// Copying the deck or the pool out of the app.
    fn export_menu(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        if ui.button("Copy deck list (Moxfield / Archidekt)").clicked() {
            acts.push(Action::Copy(self.deck.to_text(), "the deck list"));
            ui.close();
        }
        if ui.button("Copy deck for Mana Mixer").clicked() {
            acts.push(Action::Copy(league::export_deck(&self.deck, &self.db), "the Mana Mixer deck list"));
            ui.close();
        }
        if ui.button("Copy my whole pool for Mana Mixer").clicked() {
            acts.push(Action::Copy(league::export_pool(&self.db, &self.coll), "your pool list"));
            ui.close();
        }
    }

    /// The Settings button. Its menu stays open while things in it are changed, until a click
    /// beside it.
    fn settings_button(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let stay = egui::containers::menu::MenuConfig::new()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        egui::containers::menu::MenuButton::new("Settings")
            .config(stay)
            .ui(ui, |ui| self.settings_menu(ui, acts));
    }

    /// The Settings menu. It never grows past the window and scrolls when it's longer, so at
    /// a large text size the control that set it stays in reach.
    fn settings_menu(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let screen = ui.ctx().content_rect();
        ui.set_max_width((screen.width() - 24.0).min(460.0));
        let height = (screen.height() - 70.0).max(120.0);
        ScrollArea::vertical()
            .id_salt("settings_menu")
            .max_height(height)
            // (Else a popup's own limit, about 400 px, cuts it short.)
            .min_scrolled_height(height)
            .show(ui, |ui| self.settings_items(ui, acts));
    }

    /// What the Settings menu holds: card images, ratings data, zoom, readability.
    #[allow(unused_variables)]
    fn settings_items(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        // A phone gets - and + instead of sliders: a swipe that began on a slider changed it.
        let narrow = Self::narrow(ui);
        #[cfg(target_arch = "wasm32")]
        if Self::narrow(ui) {
            // On a computer this note is on the header's "web preview" label.
            ui.label(RichText::new(WEB_NOTE).small().weak());
            ui.separator();
        }
        if ui.button("Import my pool from Mana Mixer...").clicked() {
            self.tab = Tab::Collection;
            ui.close();
        }
        ui.separator();
        if ui
            .checkbox(&mut self.settings.real_images, "Show official card images (full art, from Scryfall)")
            .changed()
        {
            self.images.enabled = self.settings.real_images;
            self.save_settings();
        }
        ui.label(
            RichText::new(format!(
                "{} images saved on this device, {} downloading, {} unavailable. Each image is downloaded once and then kept.",
                self.images.loaded(),
                self.images.pending(),
                self.images.failures()
            ))
            .small(),
        );
        // Desktop only: the images folder (the web keeps images in the browser).
        #[cfg(not(target_arch = "wasm32"))]
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.images.folder().display().to_string()).small().weak());
            if small_btn(ui, "Open folder").clicked() {
                let dir = self.images.folder().to_path_buf();
                let _ = crate::vfs::create_dir_all(&dir);
                let opener = if cfg!(windows) {
                    "explorer"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                let _ = std::process::Command::new(opener).arg(&dir).spawn();
            }
        });
        if let Some(e) = &self.images.last_error {
            ui.label(RichText::new(format!("Last download problem: {}", e)).small().color(Color32::from_rgb(255, 170, 120)));
        }
        if ui.button("Download images for my whole pool").clicked() {
            let names: Vec<String> = self.coll.counts.keys().cloned().collect();
            let cards: Vec<Card> = names.iter().filter_map(|n| self.db.get(n).cloned()).collect();
            let n = self.images.prefetch(cards.iter());
            self.status = format!("Downloading {} card images in the background.", n);
            ui.close();
        }
        if ui.button("Download images for the whole set (for drafting)").clicked() {
            let cards: Vec<Card> = self.db.cards.iter().filter(|c| !c.is_basic()).cloned().collect();
            let n = self.images.prefetch(cards.iter());
            self.status = format!("Downloading {} card images in the background (about a minute).", n);
            ui.close();
        }
        if self.images.failures() > 0 && ui.button("Retry images that failed").clicked() {
            self.images.retry_failed();
        }
        ui.separator();
        ui.label(RichText::new("Rankings data").strong());
        ui.label(
            RichText::new(if self.db.edhrec.is_empty() {
                "No EDHREC data yet.".to_string()
            } else {
                format!(
                    "EDHREC from {} ({} cards ranked, {} commander pages).",
                    self.db.edhrec.fetched,
                    self.db.edhrec.ranked_cards(),
                    self.db.edhrec.commander_count()
                )
            })
            .small(),
        );
        if !self.db.tags_date.is_empty() {
            ui.label(RichText::new(format!("Scryfall Tagger tags from {}.", self.db.tags_date)).small());
        }
        ui.label(
            RichText::new("Downloaded once and saved; re-downloaded only when you press a button below.")
                .small()
                .weak(),
        );
        if ui.add_enabled(self.data_job.is_none(), egui::Button::new(UPDATE_RATINGS)).clicked() {
            self.start_data_download();
            ui.close();
        }
        // Desktop only: the web version can't download the card database.
        if cfg!(not(target_arch = "wasm32"))
            && ui
                .add_enabled(self.data_job.is_none(), egui::Button::new("Update card database (all league sets)"))
            .on_hover_text("Adds new cards from Marvel Super Heroes, The Hobbit, Reality Fracture, Nauctis and Foundations via Scryfall")
            .clicked()
        {
            self.force_card_update = true;
            self.start_data_download();
            ui.close();
        }
        ui.separator();
        if ui
            .checkbox(&mut self.settings.hover_zoom, "Zoom in on a card when the mouse rests on it")
            .changed()
        {
            self.save_settings();
        }
        ui.add_enabled_ui(self.settings.hover_zoom, |ui| {
            ui.label("Zoomed card size");
            let v = &mut self.settings.zoom_width;
            let changed = if narrow {
                stepper(ui, v, 260.0..=620.0, 20.0, |v| format!("{:.0}", v))
            } else {
                ui.add(egui::Slider::new(v, 260.0..=620.0)).changed()
            };
            if changed {
                self.save_settings();
            }
        });
        ui.separator();
        ui.label(RichText::new("Readability").strong());
        let size = ui.horizontal_wrapped(|ui| {
            ui.label("Text and controls size");
            if narrow {
                ui.end_row();
                if stepper(ui, &mut self.settings.text_scale, 0.8..=1.8, 0.1, |v| format!("{:.0}%", v * 100.0)) {
                    self.save_settings();
                }
                return;
            }
            // The new size applies when the slider is let go: applied during the drag, it moved
            // the slider under the finger and the value ran away.
            let id = egui::Id::unique("text_scale_drag");
            let mut v = ui.data(|d| d.get_temp(id)).unwrap_or(self.settings.text_scale);
            let r = ui.add(
                egui::Slider::new(&mut v, 0.8..=1.8)
                    .step_by(0.05)
                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
            );
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                ui.data_mut(|d| d.remove::<f32>(id));
                self.settings.text_scale = v;
                self.save_settings();
            } else if r.dragged() {
                ui.data_mut(|d| d.insert_temp(id, v));
            }
        });
        if !narrow {
            size.response.on_hover_text("Ctrl and + / Ctrl and - also change it, Ctrl and 0 resets it.");
        }
        if ui
            .checkbox(&mut self.settings.high_contrast, "High-contrast text (brighter notes and hints)")
            .changed()
        {
            apply_contrast(ui.ctx(), self.settings.high_contrast);
            self.save_settings();
        }
        ui.separator();
        ui.label("Card size in lists");
        let v = &mut self.settings.card_width;
        let changed = if narrow {
            stepper(ui, v, 100.0..=240.0, 10.0, |v| format!("{:.0}", v))
        } else {
            ui.add(egui::Slider::new(v, 100.0..=240.0)).changed()
        };
        if changed {
            self.save_settings();
        }
    }

    /// Every page in one menu, for a one-row phone header.
    fn pages_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Pages ▾", |ui| {
            for (name, pages) in GROUPS.iter() {
                if let [(t, _)] = pages {
                    // A section of one page opens at once.
                    if ui.button(*name).clicked() {
                        self.tab = *t;
                        ui.close();
                    }
                    continue;
                }
                ui.menu_button(*name, |ui| {
                    for (t, label) in pages.iter() {
                        if ui.selectable_label(self.tab == *t, *label).clicked() {
                            self.tab = *t;
                            ui.close();
                        }
                    }
                });
            }
        });
    }

    /// A phone during a game: one row instead of the title, the sections and their pages,
    /// so the table gets the height. "Pages" leads everywhere else; the game waits.
    fn game_bar(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            self.pages_menu(ui);
            self.settings_button(ui, acts);
            if self.play.on_table() {
                let label = if self.play.side_open { "Close log" } else { "Game & log" };
                if ui.selectable_label(self.play.side_open, label).clicked() {
                    self.play.side_open = !self.play.side_open;
                }
            }
        });
    }

    fn top_bar(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        if Self::narrow(ui) && self.tab == Tab::Play && self.play.in_game() {
            self.game_bar(ui, acts);
            return;
        }
        if Self::narrow(ui) && self.tab == Tab::Night && self.night.game.playing() {
            // Wrapped: with large text the row is wider than the screen.
            ui.horizontal_wrapped(|ui| {
                self.pages_menu(ui);
                self.night_bar(ui);
            });
            return;
        }
        // Wrapped, so a narrow window or large text size never pushes Settings off screen.
        ui.horizontal_wrapped(|ui| {
            let narrow = Self::narrow(ui);
            if narrow {
                // Phone: session, deck name, Deck menu and Settings share one row; the
                // app's name is on the home screen icon and the page title.
                ui.spacing_mut().item_spacing.x = 6.0;
            } else {
                ui.label(
                    RichText::new("Commander League Deck Optimizer")
                        .heading()
                        .strong()
                        .color(Color32::from_rgb(255, 205, 80)),
                );
                #[cfg(target_arch = "wasm32")]
                ui.label(RichText::new("web preview").small().color(Color32::from_rgb(140, 200, 255)))
                    .on_hover_text(WEB_NOTE);
                ui.separator();
            }
            // Session picker.
            let current = league::session(self.rules.session);
            let label = match current {
                Some(s) if narrow => format!("Session {}", s.number),
                None if narrow => "Custom".to_string(),
                Some(s) => {
                    let (size, single) = s.deck_rules();
                    format!(
                        "Session {} · {} · {} cards{}",
                        s.number,
                        s.date_label(),
                        size,
                        if single { " · singleton" } else { "" }
                    )
                }
                None => format!("Custom rules · {} cards", self.rules.deck_size),
            };
            egui::ComboBox::from_id_salt("session")
                .selected_text(label)
                .width(if narrow { 96.0 } else { 300.0 })
                .show_ui(ui, |ui| {
                    let next = league::upcoming_session().number;
                    for s in &league::SESSIONS {
                        let (size, single) = s.deck_rules();
                        let text = format!(
                            "{:>2}. {} - {} cards{}{}",
                            s.number,
                            s.date_label(),
                            size,
                            if single { ", singleton" } else { "" },
                            if s.number == next { "  (next)" } else { "" }
                        );
                        if ui.selectable_label(self.rules.session == s.number, text).clicked() {
                            acts.push(Action::Session(s.number));
                        }
                    }
                });
            if narrow {
                // Phone: the deck name and one Deck menu (save, open, new, undo, export).
                ui.add(
                    egui::TextEdit::singleline(&mut self.deck_name)
                        .hint_text("Deck name")
                        .desired_width((ui.available_size_before_wrap().x - 162.0).max(80.0)),
                );
                ui.menu_button("Deck ▾", |ui| {
                    if ui.button("Save").clicked() {
                        acts.push(Action::Save);
                        ui.close();
                    }
                    ui.menu_button("Open", |ui| self.open_deck_menu(ui, acts));
                    if ui.button("New deck").clicked() {
                        acts.push(Action::NewDeck);
                        ui.close();
                    }
                    if ui.add_enabled(!self.history.is_empty(), egui::Button::new("Undo")).clicked() {
                        acts.push(Action::Undo);
                        ui.close();
                    }
                    ui.menu_button("Export", |ui| self.export_menu(ui, acts));
                });
                self.settings_button(ui, acts);
                return;
            }
            ui.separator();
            ui.label("Deck:");
            ui.add(egui::TextEdit::singleline(&mut self.deck_name).desired_width(140.0));
            if ui.button("Save").on_hover_text("Save to the decks folder").clicked() {
                acts.push(Action::Save);
            }
            ui.menu_button("Open", |ui| self.open_deck_menu(ui, acts));
            if ui.button("New").clicked() {
                acts.push(Action::NewDeck);
            }
            if ui.add_enabled(!self.history.is_empty(), egui::Button::new("Undo")).clicked() {
                acts.push(Action::Undo);
            }
            ui.menu_button("Export", |ui| self.export_menu(ui, acts));
            self.settings_button(ui, acts);
        });
        ui.add_space(2.0);
        // Sections, then the current section's pages.
        let current = GROUPS
            .iter()
            .position(|(_, pages)| pages.iter().any(|(t, _)| *t == self.tab))
            .unwrap_or(0);
        // On a phone the five sections fit one row at a slightly smaller size.
        let (group_size, page_size) = if Self::narrow(ui) { (15.0, 13.0) } else { (16.0, 13.5) };
        ui.horizontal_wrapped(|ui| {
            if Self::narrow(ui) {
                ui.spacing_mut().item_spacing.x = 2.0;
                // Five sections on one row down to 360 px.
                ui.spacing_mut().button_padding.x = 9.0;
            }
            for (i, (name, pages)) in GROUPS.iter().enumerate() {
                let sel = i == current;
                let text = RichText::new(*name).size(group_size);
                let text = if sel {
                    text.strong().color(Color32::from_rgb(255, 205, 80))
                } else {
                    text
                };
                if ui.selectable_label(sel, text).clicked() && !sel {
                    self.tab = pages[0].0;
                }
            }
        });
        let pages = GROUPS[current].1;
        if pages.len() > 1 {
            let mut tabs = |ui: &mut Ui| {
                ui.add_space(4.0);
                for (t, label) in pages {
                    let sel = self.tab == *t;
                    let text = RichText::new(*label).size(page_size);
                    let r = ui.selectable_label(sel, if sel { text.strong() } else { text });
                    if r.clicked() {
                        self.tab = *t;
                        r.scroll_to_me(Some(Align::Center));
                    }
                }
            };
            if Self::narrow(ui) {
                scroll_row(ui, "pages", tabs);
            } else {
                ui.horizontal_wrapped(|ui| tabs(ui));
            }
        }
    }

    fn deck_summary(&mut self, ui: &mut Ui) {
        let total = self.deck.total_count(&self.rules);
        let size = self.rules.deck_size;
        let errors: Vec<String> = self
            .memo
            .errors
            .get_or_insert_with(|| {
                self.deck
                    .validate(&self.db, &self.coll, &self.rules)
                    .into_iter()
                    .filter(|p| p.severity == Severity::Error)
                    .map(|p| p.message)
                    .collect()
            })
            .clone();
        ui.horizontal_wrapped(|ui| {
            let frac = (total as f32 / size.max(1) as f32).min(1.0);
            ui.add(
                egui::ProgressBar::new(frac)
                    .desired_width(ui.available_width().min(150.0))
                    .text(format!("{}/{} cards", total, size)),
            );
            if errors.is_empty() {
                ui.label(
                    RichText::new("Legal")
                        .color(Color32::from_rgb(110, 220, 120))
                        .strong(),
                );
            } else {
                ui.label(
                    RichText::new(format!("{} to fix (hover)", errors.len()))
                        .color(Color32::from_rgb(255, 120, 100))
                        .strong(),
                )
                .on_hover_ui(|ui| {
                    for e in &errors {
                        ui.label(e.as_str());
                    }
                });
            }
            self.best_archetype_label(ui);
            // The playtest lab, running or done.
            let lab = if let Some(job) = &self.lab_job {
                Some(format!("Playtest lab {:.0}%...", job.fraction() * 100.0))
            } else {
                self.lab
                    .as_ref()
                    .or(self.lab_table.as_ref())
                    .filter(|r| self.deck.commander.as_deref() == Some(r.commander.as_str()))
                    .map(|r| match &r.best {
                        Some(b) if b.deck.cards == self.deck.cards => {
                            "Playtest lab: best combination applied".to_string()
                        }
                        Some(b) => format!(
                            "Playtest lab: {} swaps measured {} pts",
                            b.swaps.len(),
                            crate::lab::pts_se(&b.gain)
                        ),
                        None => "Playtest lab: no change beats this build".to_string(),
                    })
            };
            if let Some(text) = lab {
                ui.separator();
                if ui
                    .link(text)
                    .on_hover_text("Open the Playtest Lab tab")
                    .clicked()
                {
                    self.tab = Tab::Lab;
                }
            }
        });
    }

    // ------------------------------------------------------------------ build tab

    fn pool_cards(&self) -> Vec<&Card> {
        let identity = self.deck.identity(&self.db);
        let q = crate::db::normalize(&self.search);
        let any_color = self.colors.iter().any(|b| *b);
        let mut cards: Vec<&Card> = self
            .db
            .cards
            .iter()
            .filter(|c| {
                self.whole_set
                    || self.coll.owned(&c.name) > 0
                    || (c.is_basic() && self.rules.unlimited_basics)
            })
            .filter(|c| !c.is_basic() || self.type_filter == 6)
            .filter(|c| {
                q.is_empty()
                    || crate::db::normalize(&c.name).contains(&q)
                    || c.type_line.to_lowercase().contains(&q)
                    || c.oracle_text.to_lowercase().contains(&q)
            })
            .filter(|c| {
                if !any_color {
                    return true;
                }
                let id = c.identity();
                (self.colors[5] && id.is_empty())
                    || (0..5).any(|i| self.colors[i] && id.contains(i))
            })
            .filter(|c| match self.type_filter {
                0 => true,
                7 => c.is_legendary(),
                i => c.type_line.contains(TYPE_FILTERS[i]),
            })
            .filter(|c| self.role_filter.is_none_or(|r| c.has_role(r)))
            .filter(|c| self.mv_max >= 7 || c.mana_value() <= self.mv_max)
            .filter(|c| !self.fits_only || identity.is_none_or(|id| c.identity().is_subset_of(id)))
            .filter(|c| !self.avail_only || self.available(c) > 0)
            .filter(|c| self.set_filter.is_empty() || c.set == self.set_filter)
            .collect();
        match self.sort {
            SortBy::Name => cards.sort_by(|a, b| a.name.cmp(&b.name)),
            SortBy::ManaValue => {
                cards.sort_by(|a, b| a.cmc.partial_cmp(&b.cmc).unwrap().then(a.name.cmp(&b.name)))
            }
            SortBy::Score => {
                let mut scored: Vec<(f32, &Card)> = cards
                    .into_iter()
                    .map(|c| {
                        let s = self
                            .memo
                            .scores
                            .as_ref()
                            .and_then(|m| m.get(&c.name).copied());
                        (
                            s.unwrap_or_else(|| {
                                analysis::score_card(c, &self.deck, &self.db, &self.rules).0
                            }),
                            c,
                        )
                    })
                    .collect();
                scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
                cards = scored.into_iter().map(|(_, c)| c).collect();
            }
            SortBy::Type => cards.sort_by(|a, b| {
                a.main_type()
                    .cmp(b.main_type())
                    .then(a.cmc.partial_cmp(&b.cmc).unwrap())
                    .then(a.name.cmp(&b.name))
            }),
        }
        cards
    }

    fn pool_panel(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            page_title(ui, if self.whole_set {
                "All league cards"
            } else {
                "Your pool"
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search name, type or text…")
                    .desired_width(ui.available_width() - 10.0),
            );
        });
        ui.horizontal_wrapped(|ui| {
            for (i, sym) in ["W", "U", "B", "R", "G", "C"].iter().enumerate() {
                let (fill, text) = cards::symbol_colors(sym);
                let on = self.colors[i];
                let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                ui.painter().circle_filled(
                    rect.center(),
                    11.0,
                    if on { fill } else { fill.gamma_multiply(0.35) },
                );
                ui.painter().circle_stroke(
                    rect.center(),
                    11.0,
                    Stroke::new(
                        if on { 2.5 } else { 1.0 },
                        if on {
                            Color32::from_rgb(255, 205, 80)
                        } else {
                            Color32::GRAY
                        },
                    ),
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    *sym,
                    FontId::proportional(12.0),
                    text,
                );
                if resp.on_hover_text("Filter by colour").clicked() {
                    self.colors[i] = !self.colors[i];
                }
            }
            egui::ComboBox::from_id_salt("type")
                .selected_text(TYPE_FILTERS[self.type_filter])
                .width(110.0)
                .show_ui(ui, |ui| {
                    for (i, t) in TYPE_FILTERS.iter().enumerate() {
                        ui.selectable_value(&mut self.type_filter, i, *t);
                    }
                });
            egui::ComboBox::from_id_salt("role")
                .selected_text(self.role_filter.map(|r| r.label()).unwrap_or("Any role"))
                .width(100.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.role_filter, None, "Any role");
                    for r in Role::ALL {
                        ui.selectable_value(&mut self.role_filter, Some(r), r.label());
                    }
                });
            // A label that doesn't wrap moves to the next line whole instead of breaking
            // mid-word (a nested horizontal layout can't wrap, and widened the panel instead).
            ui.spacing_mut().slider_width = 90.0;
            ui.add(egui::Label::new("Max MV").extend())
                .on_hover_text("Highest mana value to show");
            ui.add(
                egui::Slider::new(&mut self.mv_max, 0..=7).custom_formatter(|v, _| {
                    if v >= 7.0 {
                        "any".into()
                    } else {
                        format!("{}", v)
                    }
                }),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.fits_only, "Fits commander");
            ui.checkbox(&mut self.avail_only, "Not used up");
            ui.checkbox(&mut self.whole_set, "Show all league cards");
            let label = |code: &str| match code {
                "" => "All sets".to_string(),
                "MSH" => "Marvel Super Heroes".to_string(),
                "HOB" => "The Hobbit".to_string(),
                "FRA" => "Reality Fracture".to_string(),
                "FDN" => "Foundations".to_string(),
                "LEAGUE" => "Skill Tree & Shop".to_string(),
                other => other.to_string(),
            };
            let mut sets = vec![String::new()];
            sets.extend(self.db.league_sets());
            sets.push("LEAGUE".into());
            egui::ComboBox::from_id_salt("setfilter")
                .selected_text(label(&self.set_filter))
                .width(130.0)
                .show_ui(ui, |ui| {
                    for s in sets {
                        let text = label(&s);
                        ui.selectable_value(&mut self.set_filter, s, text);
                    }
                });
            egui::ComboBox::from_id_salt("sort")
                .selected_text(match self.sort {
                    SortBy::Type => "Sort: type",
                    SortBy::ManaValue => "Sort: mana value",
                    SortBy::Name => "Sort: name",
                    SortBy::Score => "Sort: best for deck",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.sort, SortBy::Type, "Type");
                    ui.selectable_value(&mut self.sort, SortBy::ManaValue, "Mana value");
                    ui.selectable_value(&mut self.sort, SortBy::Name, "Name");
                    ui.selectable_value(&mut self.sort, SortBy::Score, "Best for deck");
                });
        });
        let cards: Vec<Card> = self.pool_cards().into_iter().cloned().collect();
        ui.label(
            RichText::new(format!(
                "{} cards · click to inspect · double-click to add · right-click for more",
                cards.len()
            ))
            .small()
            .weak(),
        )
        .on_hover_text("The badge on each card is copies in your deck / copies you own.");
        let w = self.settings.card_width;
        ScrollArea::vertical()
            .id_salt("pool_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for card in &cards {
                        let owned = self.coll.owned(&card.name);
                        let avail = self.available(card);
                        let fits = self.fits(card);
                        let badge = if self.rules.avoids(&card.name) {
                            // On the never-use list: dimmed, and says so.
                            Some("never use".into())
                        } else if self.rules.keeps(&card.name) {
                            Some("always keep".into())
                        } else if card.is_basic() {
                            Some(format!("{} in deck", self.deck.count_of(&card.name)))
                        } else if owned == 0 {
                            Some("not owned".into())
                        } else {
                            Some(format!("{}/{}", avail.min(owned), owned))
                        };
                        let resp = self.show_card(
                            ui,
                            CardLook {
                                card,
                                width: w,
                                image: None,
                                badge,
                                dimmed: avail == 0 || !fits,
                                selected: self.selected.as_deref() == Some(card.name.as_str()),
                            },
                        );
                        self.card_interactions(&resp, card, acts);
                    }
                });
            });
    }

    /// Click / double-click / right-click behaviour shared by every card thumbnail.
    fn card_interactions(&self, resp: &egui::Response, card: &Card, acts: &mut Vec<Action>) {
        if resp.clicked() {
            acts.push(Action::Select(card.name.clone()));
        }
        if resp.double_clicked() {
            acts.push(Action::Add(card.name.clone(), 1));
        }
        let name = card.name.clone();
        let can_command = card.can_be_commander();
        let in_deck = self.deck.count_of(&card.name) > 0;
        resp.context_menu(|ui| {
            ui.label(RichText::new(&name).strong());
            if ui.button("Add to deck").clicked() {
                acts.push(Action::Add(name.clone(), 1));
                ui.close();
            }
            if in_deck && ui.button("Remove one from deck").clicked() {
                acts.push(Action::Remove(name.clone(), 1));
                ui.close();
            }
            if can_command && ui.button("Make commander").clicked() {
                acts.push(Action::SetCommander(name.clone()));
                ui.close();
            }
            if can_command && ui.button("Auto-build around it").clicked() {
                acts.push(Action::AutoBuild(name.clone(), None));
                ui.close();
            }
            let avoided = self.rules.avoids(&name);
            if ui
                .button(if avoided { "Allow this card again" } else { "Never use this card" })
                .on_hover_text("Never-use cards are left out of every build, suggestion and playtest change, whatever the simulator thinks of them.")
                .clicked()
            {
                acts.push(Action::Avoid(name.clone(), !avoided));
                ui.close();
            }
            let kept = self.rules.keeps(&name);
            if ui
                .button(if kept { "Stop always keeping it" } else { "Always keep this card" })
                .on_hover_text("Always-keep cards go into every auto-build of a deck they fit (when owned), and no optimiser, lab or upgrade suggestion cuts them.")
                .clicked()
            {
                acts.push(Action::Keep(name.clone(), !kept));
                ui.close();
            }
            if ui.button("Inspect").clicked() {
                acts.push(Action::Select(name.clone()));
                ui.close();
            }
        });
    }

    fn inspector(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let Some(name) = self.selected.clone() else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Click a card to see it here.").weak());
            });
            return;
        };
        let Some(card) = self.card(&name).cloned() else {
            return;
        };
        ScrollArea::vertical().id_salt("inspector").show(ui, |ui| {
            let w = (ui.available_width() - 8.0).min(420.0);
            let tex = self.full_texture(&card);
            ui.vertical_centered(|ui| {
                card_widget(
                    ui,
                    CardLook {
                        card: &card,
                        width: w,
                        image: tex.as_ref(),
                        badge: None,
                        dimmed: false,
                        selected: false,
                    },
                );
            });
            if tex.is_some() {
                // The picture shows the printed text; repeat it below for easy reading.
                ui.label(RichText::new(card.front_text()).size(13.0));
            }
            // Double-faced and Adventure cards: the other side, as a card of its own.
            if let Some(back) = card.back_face() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Other side: {}", back.name))
                        .strong()
                        .size(13.0),
                );
                ui.vertical_centered(|ui| {
                    card_widget(
                        ui,
                        CardLook {
                            card: &back,
                            width: w,
                            image: None,
                            badge: None,
                            dimmed: false,
                            selected: false,
                        },
                    );
                });
                ui.label(
                    RichText::new(format!(
                        "{} {}\n{}{}\n{}",
                        back.name,
                        back.mana_cost,
                        back.type_line,
                        match (&back.power, &back.toughness) {
                            (Some(p), Some(t)) => format!(" ({}/{})", p, t),
                            _ => String::new(),
                        },
                        back.oracle_text
                    ))
                    .size(13.0),
                );
            }
            ui.add_space(4.0);
            let owned = self.coll.owned(&card.name);
            let used = self.deck.used(&card.name);
            let avail = self.available(&card);
            ui.label(format!(
                "In your pool: {} · in deck: {} · can add: {}",
                owned,
                used,
                if avail >= 99 {
                    "any".to_string()
                } else {
                    avail.to_string()
                }
            ));
            ui.label(format!(
                "{} · {} {} · trade value {} VP (claim cost {} VP)",
                card.rarity,
                if card.set.is_empty() {
                    "MSH"
                } else {
                    &card.set
                },
                card.collector_number.clone().unwrap_or_default(),
                league::vp_value(&card),
                league::claim_cost(&card)
            ));
            self.card_facts(ui, &card);
            if !card.tags.is_empty() {
                ui.label(RichText::new(format!("Scryfall tags: {}", card.tags.join(", "))).small())
                    .on_hover_text("Community Tagger tags from Scryfall - used to confirm roles and synergy");
            }
            for line in crate::edhrec::card_summary(&self.db.edhrec, &card.name, &self.deck.commanders()) {
                ui.label(RichText::new(line).small());
            }
            if card.can_be_commander() {
                if let Some(s) = self.db.commander_stat(&card.name) {
                    ui.label(
                        RichText::new(format!(
                            "As a commander: {:.0}% win rate in {} logged games ({}; 25% is average in 4-player pods)",
                            s.win_rate * 100.0,
                            s.games,
                            s.source
                        ))
                        .small(),
                    );
                }
            }
            ui.horizontal_wrapped(|ui| {
                let fits = self.fits(&card);
                if ui
                    .add_enabled(avail > 0 && fits, egui::Button::new("+ Add to deck"))
                    .clicked()
                {
                    acts.push(Action::Add(card.name.clone(), 1));
                }
                if ui
                    .add_enabled(
                        self.deck.count_of(&card.name) > 0,
                        egui::Button::new("- Remove"),
                    )
                    .clicked()
                {
                    acts.push(Action::Remove(card.name.clone(), 1));
                }
                if card.can_be_commander() {
                    if ui.button("Make commander").clicked() {
                        acts.push(Action::SetCommander(card.name.clone()));
                    }
                    if ui.button("Auto-build").clicked() {
                        acts.push(Action::AutoBuild(card.name.clone(), None));
                    }
                }
                if card.name == PIPER || card.oracle_text.contains("Partner") {
                    if ui.button("Add as 2nd commander").clicked() {
                        acts.push(Action::SetPartner(Some(card.name.clone())));
                    }
                }
            });
            if !self.fits(&card) {
                ui.colored_label(
                    Color32::from_rgb(255, 150, 110),
                    format!(
                        "Outside your commander's colours ({}).",
                        self.deck
                            .identity(&self.db)
                            .map(|i| i.to_string())
                            .unwrap_or_default()
                    ),
                );
            } else if !card.is_land() && self.deck.commander.is_some() {
                let (score, why) = analysis::score_card(&card, &self.deck, &self.db, &self.rules);
                ui.label(RichText::new(format!("Fit for this deck: {:.1}", score)).strong());
                for w in why {
                    ui.label(RichText::new(format!("  • {}", w)).small());
                }
            }
            let roles: Vec<&str> = card.roles().iter().map(|r| r.label()).collect();
            if !roles.is_empty() {
                ui.label(RichText::new(format!("Roles: {}", roles.join(", "))).small());
            }
            let parsed = card.parsed();
            egui::CollapsingHeader::new(RichText::new("How the app reads this card").small())
                .id_salt(("reads", &card.name))
                .show(ui, |ui| {
                    for line in parsed.describe() {
                        ui.label(RichText::new(format!("• {}", line)).small());
                    }
                    if let Some(r) = parsed.removal() {
                        ui.label(
                            RichText::new(format!(
                                "Removal: {} ({:.1} points{}{})",
                                r.label,
                                r.points,
                                if r.mass { ", board wipe" } else { "" },
                                if r.repeatable { ", repeatable" } else { "" }
                            ))
                            .small()
                            .color(Color32::from_rgb(150, 220, 150)),
                        );
                    }
                    for u in &parsed.unparsed {
                        ui.label(
                            RichText::new(format!("? not understood: {}", u))
                                .small()
                                .color(Color32::from_rgb(255, 190, 110)),
                        );
                    }
                });
            if !parsed.unparsed.is_empty() {
                ui.label(
                    RichText::new("? Some of this card's text isn't modelled - its scores may miss part of what it does.")
                        .small()
                        .color(Color32::from_rgb(255, 190, 110)),
                );
            }
            if !card.is_verified() {
                ui.colored_label(
                    Color32::YELLOW,
                    "Text not fully verified - check the physical card.",
                );
            }
            ui.label(RichText::new(&card.note).small().weak());
        });
    }

    fn deck_panel(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let narrow = Self::narrow(ui);
        // Commander row.
        ui.horizontal(|ui| {
            // A small phone, or a phone at a large text size: a smaller card leaves room for
            // the buttons beside it.
            let cmd_w = if ui.available_width() < 320.0 { 72.0 } else { 118.0 };
            let commanders: Vec<String> = self.deck.commanders().into_iter().cloned().collect();
            if commanders.is_empty() {
                let (rect, resp) = ui.allocate_exact_size(card_size(cmd_w), Sense::click());
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::from(6.0),
                    Stroke::new(2.0, Color32::from_gray(90)),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "No commander\n(Commanders tab)",
                    FontId::proportional(12.0),
                    Color32::GRAY,
                );
                if resp.clicked() {
                    self.tab = Tab::Commanders;
                }
            }
            for name in &commanders {
                if let Some(card) = self.card(name).cloned() {
                    let badge = if *name == PIPER {
                        self.deck.piper_color.map(|c| format!("adds {}", c))
                    } else {
                        Some("Commander".into())
                    };
                    let resp = self.show_card(
                        ui,
                        CardLook {
                            card: &card,
                            width: cmd_w,
                            image: None,
                            badge,
                            dimmed: false,
                            selected: false,
                        },
                    );
                    if resp.clicked() {
                        acts.push(Action::Select(card.name.clone()));
                    }
                    if *name == PIPER {
                        resp.context_menu(|ui| {
                            if ui.button("Remove The Prismatic Piper").clicked() {
                                acts.push(Action::SetPartner(None));
                                ui.close();
                            }
                        });
                    }
                }
            }
            ui.vertical(|ui| {
                // Wrap the buttons inside what is left beside the commander card (on a phone
                // they ran off the right edge).
                ui.set_max_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    page_title(ui, 
                        self.deck
                            .commander
                            .clone()
                            .unwrap_or_else(|| "New deck".into()),
                    );
                    if let Some(id) = self.deck.identity(&self.db) {
                        identity_dots(ui, id, 16.0);
                    }
                });
                self.deck_summary(ui);
                ui.horizontal_wrapped(|ui| {
                    let cmd = self.deck.commander.clone();
                    if ui
                        .add_enabled(cmd.is_some(), egui::Button::new("Auto-build"))
                        .on_hover_text(
                            "Fill the deck with the best cards from your pool for this commander",
                        )
                        .clicked()
                    {
                        let piper = if self.deck.partner.as_deref() == Some(PIPER) {
                            self.deck.piper_color
                        } else {
                            None
                        };
                        acts.push(Action::AutoBuild(cmd.unwrap(), piper));
                    }
                    if ui.button("Fill with basic lands").clicked() {
                        acts.push(Action::Fill);
                    }
                    if ui.button("Clear").clicked() {
                        acts.push(Action::ClearDeck);
                    }
                    ui.separator();
                    ui.selectable_value(&mut self.settings.visual_deck, true, "Cards");
                    ui.selectable_value(&mut self.settings.visual_deck, false, "List");
                    if Self::narrow(ui) {
                        ui.end_row();
                    } else {
                        ui.separator();
                    }
                    ui.add(egui::Label::new(RichText::new("Group by").weak()).wrap_mode(egui::TextWrapMode::Extend));
                    let before = self.settings.group_by_job;
                    ui.selectable_value(&mut self.settings.group_by_job, false, "Mana value");
                    ui.selectable_value(&mut self.settings.group_by_job, true, "Job")
                        .on_hover_text("Columns by what the cards do: locks, answers, card advantage, ramp, threats - and filler, cards with no job.");
                    if before != self.settings.group_by_job {
                        self.save_settings();
                    }
                });
                // The Prismatic Piper offer for mono-colour commanders.
                if let Some(cmd) = self.deck.commander.as_ref().and_then(|c| self.db.get(c)) {
                    if cmd.identity().count() == 1 {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Add a 2nd colour with The Prismatic Piper:").small(),
                            );
                            for (i, c) in COLORS.iter().enumerate() {
                                if cmd.identity().contains(i) {
                                    continue;
                                }
                                let (fill, text) = cards::symbol_colors(&c.to_string());
                                let chosen = self.deck.piper_color == Some(*c);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(c.to_string()).color(text).strong(),
                                        )
                                        .fill(fill)
                                        .selected(chosen),
                                    )
                                    .clicked()
                                {
                                    acts.push(Action::PiperColor(*c));
                                }
                            }
                            if self.deck.partner.is_some() && small_btn(ui, "none").clicked() {
                                acts.push(Action::SetPartner(None));
                            }
                        });
                    }
                }
            });
        });
        ui.separator();
        // Basic land controls.
        if let Some(id) = self.deck.identity(&self.db) {
            let narrow = Self::narrow(ui);
            ui.horizontal_wrapped(|ui| {
                if narrow {
                    ui.spacing_mut().item_spacing.x = 5.0;
                } else {
                    ui.label(RichText::new("Basic lands:").strong());
                }
                for i in id.indices() {
                    let name = BASIC_FOR_COLOR[i];
                    let n = self.deck.count_of(name);
                    let (fill, text) = cards::symbol_colors(&COLORS[i].to_string());
                    // One colour's controls stay together, in a box of known width so the row
                    // can wrap it to the next line (a plain group can't wrap: its width isn't
                    // known before it is drawn, and on a phone the row ran off the screen).
                    let h = ui.spacing().interact_size.y;
                    ui.allocate_ui(vec2(if narrow { 114.0 } else { 165.0 }, h), |ui| ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(" {} ", COLORS[i]))
                                .background_color(fill)
                                .color(text)
                                .strong(),
                        );
                        // On a phone the coloured letter names the land, so three fit a row.
                        ui.label(if narrow { n.to_string() } else { format!("{} {}", n, name) })
                            .on_hover_text(name);
                        if step_button(ui, "-").on_hover_text(format!("One {} fewer", name)).clicked() {
                            acts.push(Action::Remove(name.into(), 1));
                        }
                        if step_button(ui, "+").on_hover_text(format!("One more {}", name)).clicked() {
                            acts.push(Action::Add(name.into(), 1));
                        }
                    }));
                    if !narrow {
                        ui.add_space(8.0);
                    }
                }
                let st = analysis::stats(&self.deck, &self.db);
                let (lo, hi) = analysis::land_range(&self.rules);
                ui.add(egui::Label::new(
                    RichText::new(format!(
                        "Lands: {} (usual {}-{}) · castable on curve {:.0}%",
                        st.lands,
                        lo,
                        hi,
                        crate::mana::castability(&self.deck, &self.db).mean * 100.0
                    ))
                    // Green inside the usual range. The builder's own limit (land_cap) is a
                    // build heuristic, not a league rule, so a hand-tuned deck above it is fine.
                    .color(
                        if st.lands >= lo && st.lands <= hi {
                            Color32::from_rgb(140, 220, 140)
                        } else {
                            Color32::from_rgb(255, 190, 110)
                        },
                    ),
                ).wrap_mode(egui::TextWrapMode::Extend));
            });
            ui.separator();
        }
        let mut body = |this: &mut Self, ui: &mut Ui| {
            if this.deck.cards.is_empty() {
                ui.label(RichText::new("The deck is empty. Double-click cards in your pool to add them, or press Auto-build.").weak());
            } else if this.settings.visual_deck {
                this.visual_deck(ui, acts);
            } else {
                this.list_deck(ui, acts);
            }
        };
        if narrow {
            // Phone: the whole page scrolls (see deck_panel's caller), so the deck takes its
            // full height; a fixed-height box here left it a sliver above the suggestions.
            body(self, ui);
        } else {
            let avail_h = ui.available_height();
            ScrollArea::both()
                .id_salt("deck_scroll")
                .max_height(avail_h - 190.0)
                .auto_shrink([false, false])
                .show(ui, |ui| body(self, ui));
        }
        ui.separator();
        self.suggestion_strip(ui, acts);
    }

    /// Cards in columns by mana value, stacked like a real table spread.
    fn visual_deck(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let by_job = self.settings.group_by_job;
        let mut cols: Vec<Vec<(Card, u32)>> = vec![Vec::new(); 7];
        for (name, n) in self.deck.cards.clone() {
            if let Some(c) = self.card(&name).cloned() {
                let col = if by_job {
                    crate::cohesion::Category::ALL
                        .iter()
                        .position(|k| *k == crate::cohesion::category(&c))
                        .unwrap_or(5)
                } else if c.is_land() {
                    6
                } else {
                    analysis::curve_bucket(c.mana_value())
                };
                cols[col].push((c, n));
            }
        }
        // The colour key for the stripe on each card.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for k in crate::cohesion::Category::ALL.iter().take(6) {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter()
                    .rect_filled(r, CornerRadius::same(2), category_color(*k));
                ui.label(RichText::new(k.label()).small());
                ui.add_space(6.0);
            }
        });
        for col in cols.iter_mut() {
            col.sort_by(|a, b| {
                a.0.cmc
                    .partial_cmp(&b.0.cmc)
                    .unwrap()
                    .then(a.0.name.cmp(&b.0.name))
            });
        }
        let used = cols.iter().filter(|c| !c.is_empty()).count().max(1) as f32;
        let w = ((ui.available_width() - used * 10.0) / used).clamp(104.0, 150.0);
        let step = w * 0.25;
        // As many columns per row as fit: with many mana values in a narrow window the columns
        // used to run off the right edge, hiding the 6+ and Lands columns.
        let shown: Vec<usize> = (0..cols.len()).filter(|&i| !cols[i].is_empty()).collect();
        let per_row = ((ui.available_width() + 10.0) / (w + 10.0))
            .floor()
            .max(1.0) as usize;
        for chunk in shown.chunks(per_row) {
            ui.horizontal_top(|ui| {
                for &i in chunk {
                    let col = &cols[i];
                    ui.vertical(|ui| {
                        let count: u32 = col.iter().map(|(_, n)| n).sum();
                        let title = if by_job {
                            crate::cohesion::Category::ALL[i].label().to_string()
                        } else if i == 6 {
                            "Lands".to_string()
                        } else {
                            format!("MV {}", curve_label(i))
                        };
                        ui.label(RichText::new(format!("{} ({})", title, count)).strong());
                        if col.is_empty() {
                            ui.allocate_space(vec2(w, 10.0));
                            return;
                        }
                        let full = card_size(w);
                        let height = full.y + step * (col.len() as f32 - 1.0);
                        let (area, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
                        for (k, (card, n)) in col.iter().enumerate() {
                            let top = area.top() + step * k as f32;
                            let rect = egui::Rect::from_min_size(pos2(area.left(), top), full);
                            let hit = if k + 1 == col.len() {
                                rect
                            } else {
                                egui::Rect::from_min_size(rect.min, vec2(w, step))
                            };
                            let resp = ui.interact(
                                hit,
                                ui.scope_id().with(("deckcard", &card.name)),
                                Sense::click(),
                            );
                            let tex = if self.settings.real_images && ui.is_rect_visible(rect) {
                                self.images.thumb(card)
                            } else {
                                None
                            };
                            paint_card(
                                ui,
                                rect,
                                &CardLook {
                                    card,
                                    width: w,
                                    image: tex.as_ref(),
                                    badge: if *n > 1 {
                                        Some(format!("x{}", n))
                                    } else {
                                        None
                                    },
                                    dimmed: false,
                                    selected: self.selected.as_deref() == Some(card.name.as_str()),
                                },
                                resp.hovered(),
                            );
                            // A stripe in the colour of the card's job (orange = filler).
                            let cat = crate::cohesion::category(card);
                            if cat != crate::cohesion::Category::Land {
                                let visible = if k + 1 == col.len() { full.y } else { step };
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_size(rect.min, vec2(4.0, visible)),
                                    CornerRadius::ZERO,
                                    category_color(cat),
                                );
                            }
                            if resp.clicked() {
                                acts.push(Action::Select(card.name.clone()));
                            }
                            if resp.double_clicked() {
                                acts.push(Action::Remove(card.name.clone(), 1));
                            }
                            let name = card.name.clone();
                            let jobs = crate::cohesion::jobs(card);
                            let job_note = if card.is_land() {
                                String::new()
                            } else if jobs.is_empty() {
                                "Job: none (filler) · ".to_string()
                            } else {
                                format!(
                                    "Job: {} · ",
                                    jobs.iter().map(|j| j.label()).collect::<Vec<_>>().join(", ")
                                )
                            };
                            let resp = self.with_zoom(
                                resp,
                                card,
                                Some(format!("{}Click to inspect · double-click to remove one", job_note)),
                            );
                            resp.context_menu(|ui| {
                                if ui.button("Remove one").clicked() {
                                    acts.push(Action::Remove(name.clone(), 1));
                                    ui.close();
                                }
                                if ui.button("Add another").clicked() {
                                    acts.push(Action::Add(name.clone(), 1));
                                    ui.close();
                                }
                                if ui
                                    .button("Never use this card")
                                    .on_hover_text("Removes it and keeps it out of every build, suggestion and playtest change.")
                                    .clicked()
                                {
                                    acts.push(Action::Avoid(name.clone(), true));
                                    ui.close();
                                }
                            });
                        }
                    });
                }
            });
            ui.add_space(4.0);
        }
    }

    fn list_deck(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let cards: Vec<(Card, u32)> = analysis::resolved(&self.deck, &self.db)
            .into_iter()
            .map(|(c, n)| (c.clone(), n))
            .collect();
        for t in [
            "Creature",
            "Planeswalker",
            "Instant",
            "Sorcery",
            "Artifact",
            "Enchantment",
            "Battle",
            "Other",
            "Land",
        ] {
            let mut group: Vec<&(Card, u32)> =
                cards.iter().filter(|(c, _)| c.main_type() == t).collect();
            if group.is_empty() {
                continue;
            }
            group.sort_by(|a, b| {
                a.0.cmc
                    .partial_cmp(&b.0.cmc)
                    .unwrap()
                    .then(a.0.name.cmp(&b.0.name))
            });
            let total: u32 = group.iter().map(|(_, n)| n).sum();
            ui.label(
                RichText::new(format!("{} ({})", t, total))
                    .strong()
                    .size(15.0),
            );
            for (card, n) in group {
                ui.horizontal(|ui| {
                    if step_button(ui, "-").clicked() {
                        acts.push(Action::Remove(card.name.clone(), 1));
                    }
                    ui.label(RichText::new(format!("{}", n)).monospace());
                    if step_button(ui, "+").clicked() {
                        acts.push(Action::Add(card.name.clone(), 1));
                    }
                    let color = cards::frame_color(card);
                    let resp = ui.add(
                        egui::Label::new(
                            RichText::new(&card.name).color(cards::lighten_for_text(color)),
                        )
                        .sense(Sense::click()),
                    );
                    let resp = self.with_zoom(resp, card, None);
                    if resp.clicked() {
                        acts.push(Action::Select(card.name.clone()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        cost_widget(ui, &card.mana_cost, 16.0);
                    });
                });
            }
            ui.add_space(6.0);
        }
    }

    fn suggestion_strip(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let space = self.rules.deck_size as i64 - self.deck.total_count(&self.rules) as i64;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Suggested additions").strong());
            ui.label(
                RichText::new(format!(
                    "({} slots open · double-click to add)",
                    space.max(0)
                ))
                .small()
                .weak(),
            );
        });
        if self.deck.commander.is_none() {
            ui.label(
                RichText::new("Choose a commander to get suggestions that fit its colours.").weak(),
            );
            return;
        }
        let picks: Vec<(Card, f32, Vec<String>)> = self
            .memo
            .suggestions
            .get_or_insert_with(|| {
                analysis::suggestions_for_plan(&self.deck, &self.db, &self.coll, &self.rules)
                    .into_iter()
                    .take(12)
                    .map(|s| (s.card.clone(), s.score, s.reasons))
                    .collect()
            })
            .clone();
        ScrollArea::horizontal().id_salt("suggest").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (card, score, why) in &picks {
                    ui.vertical(|ui| {
                        let resp = self.show_card(
                            ui,
                            CardLook {
                                card,
                                width: 100.0,
                                image: None,
                                badge: Some(format!("{:.1}", score)),
                                dimmed: false,
                                selected: self.selected.as_deref() == Some(card.name.as_str()),
                            },
                        );
                        let resp = resp.on_hover_text(why.join("\n"));
                        self.card_interactions(&resp, card, acts);
                    });
                }
            });
        });
    }

    /// A phone-sized screen (or a very narrow window): side panels don't fit, so the card
    /// inspector opens as a sheet over the page and the builder shows the pool or the deck.
    pub(super) fn narrow(ui: &Ui) -> bool {
        ui.ctx().content_rect().width() < NARROW_WIDTH
    }

    /// The card inspector beside a tab: a right-hand panel, or on a narrow screen a sheet at
    /// the bottom while a card is selected.
    /// The tab's main area. On a phone-width window, a tab wider than the
    /// screen scrolls sideways instead of being cut off.
    fn central(&mut self, ui: &mut Ui, id: &'static str, f: impl FnOnce(&mut Self, &mut Ui)) {
        egui::CentralPanel::default().show(ui, |ui| {
            if Self::narrow(ui) {
                let w = ui.available_width();
                ScrollArea::horizontal().id_salt(("narrow_x", id)).auto_shrink([false, false]).show(ui, |ui| {
                    // Text wraps at the screen edge; only rows that can't wrap (tables) scroll.
                    ui.set_max_width(w);
                    f(self, ui)
                });
            } else {
                f(self, ui);
            }
        });
    }

    fn side_inspector(&mut self, ui: &mut Ui, acts: &mut Vec<Action>, id: &'static str) {
        if !Self::narrow(ui) {
            Panel::right(id)
                .resizable(true)
                .default_size(330.0)
                .show(ui, |ui| self.inspector(ui, acts));
            return;
        }
        if self.selected.is_none() {
            return;
        }
        let screen = ui.ctx().content_rect();
        let mut open = true;
        egui::Window::new("Card")
            .id(egui::Id::unique(("sheet", id)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .title_bar(true)
            .fixed_pos(egui::pos2(screen.left() + 4.0, screen.top() + screen.height() * 0.3))
            .fixed_size(egui::vec2(screen.width() - 8.0 - 12.0, screen.height() * 0.62))
            .show(ui.ctx(), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui, acts));
            });
        if !open {
            self.selected = None;
        }
    }

    fn build_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        if Self::narrow(ui) {
            // One column: the pool or the deck, switched at the top.
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.build_show_pool, false, RichText::new("Deck").strong());
                    ui.selectable_value(&mut self.build_show_pool, true, RichText::new("Your pool").strong());
                });
                ui.separator();
                if self.build_show_pool {
                    self.pool_panel(ui, acts);
                } else {
                    ScrollArea::vertical()
                        .id_salt("deck_narrow")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.deck_panel(ui, acts));
                }
            });
            self.side_inspector(ui, acts, "inspector");
            return;
        }
        // Sized from the window, so the deck in the middle always keeps room: with a small
        // window or large text the three panels used to overlap.
        let total = ui.ctx().content_rect().width();
        let insp_max = (total * 0.3).clamp(220.0, 480.0);
        let insp = Panel::right("inspector")
            .resizable(true)
            .default_size(330.0f32.min(insp_max))
            .size_range(220.0f32.min(insp_max)..=insp_max)
            .show(ui, |ui| self.inspector(ui, acts))
            .response
            .rect
            .width();
        let max_pool = (total - insp - 420.0).clamp(260.0, 900.0);
        Panel::left("pool_panel")
            .resizable(true)
            .default_size(470.0f32.min(max_pool))
            .size_range(260.0..=max_pool)
            .show(ui, |ui| self.pool_panel(ui, acts));
        egui::CentralPanel::default().show(ui, |ui| self.deck_panel(ui, acts));
    }

    // ------------------------------------------------------------------ commanders

    /// What the commander ranking depends on; when it changes, the ranking is rebuilt.
    fn ranking_key(&self) -> String {
        crate::ranking::ranking_key(&self.db, &self.coll, &self.rules)
    }

    /// Starts rebuilding the ranking on a background thread (a deck build and playtest per
    /// option, twice while the singleton preview applies).
    fn start_ranking(&mut self) {
        let key = self.ranking_key();
        if self.rank_job.as_ref().is_some_and(|j| j.key == key) {
            return;
        }
        let (db, coll, rules, weights) = (
            self.db.clone(),
            self.coll.clone(),
            self.rules.clone(),
            self.settings.weights,
        );
        let total = crate::ranking::build_count(&db, &coll, &rules).max(1);
        let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (tx, rx) = std::sync::mpsc::channel();
        let progress = done.clone();
        // The web version ranks on its workers (several cores, the page stays live).
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let on_workers = crate::webjobs::rank(&db, &coll, &rules, weights, done.clone(), tx.clone());
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        let on_workers = false;
        if !on_workers {
            crate::par::spawn(move || {
                let ranks = crate::ranking::rank_with_preview(&db, &coll, &rules, &weights, &progress);
                let _ = tx.send(ranks);
            });
        }
        self.rank_job = Some(RankJob {
            done,
            total,
            started: web_time::Instant::now(),
            rx,
            key,
        });
    }

    /// Starts the playtest lab on the current deck (or, if it isn't complete, on the deck
    /// auto-build makes for the commander), replacing any lab already running.
    fn start_lab(&mut self, effort: crate::lab::Effort) {
        self.stop_lab();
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
        if self.lab.as_ref().is_some_and(|r| r.commander != cmd.name) {
            self.lab = None;
        }
        if self
            .lab_table
            .as_ref()
            .is_some_and(|r| r.commander != cmd.name)
        {
            self.lab_table = None;
        }
        let target = self.settings.lab_target;
        let table = if target.table() {
            let g = crate::table::gauntlet(&self.table, &self.db);
            if g.is_empty() {
                self.status = "No one is ticked as at your next table (Season & Rules > My table) - the lab can't play against it.".into();
                if !target.league() {
                    return;
                }
                None
            } else {
                Some(g)
            }
        } else {
            None
        };
        let (db, coll, rules, deck) = (
            self.db.clone(),
            self.coll.clone(),
            self.rules.clone(),
            self.deck.clone(),
        );
        let mut phases = Vec::new();
        // The effort's time budget, shared by the phases.
        let parts = target.league() as usize + table.is_some() as usize;
        if target.league() {
            phases.push((false, std::sync::Arc::new(crate::lab::Progress::for_effort(effort, parts))));
        }
        if table.is_some() {
            phases.push((true, std::sync::Arc::new(crate::lab::Progress::for_effort(effort, parts))));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let ps = phases.clone();
        let name = cmd.name.clone();
        // The web version runs each phase on a worker of its own (the page stays live).
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let on_workers = crate::webjobs::workers() > 0 && {
            // Every phase is queued (the pool queues all it gets once it has started).
            let queued: Vec<bool> = phases
                .iter()
                .map(|(is_table, p)| {
                    crate::webjobs::lab(&cmd.name, &deck, &coll, &rules, effort, *is_table, p.clone(), tx.clone())
                })
                .collect();
            queued.iter().all(|&q| q)
        };
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        let on_workers = false;
        if !on_workers {
            crate::par::spawn(move || {
                for (is_table, p) in ps {
                    let report = match &table {
                        Some(g) if is_table => {
                            crate::lab::explore_with(&cmd, &deck, &db, &coll, &rules, effort, g, &p)
                        }
                        _ => crate::lab::explore(&cmd, &deck, &db, &coll, &rules, effort, &p),
                    };
                    let stopped = report.is_none();
                    if tx.send((is_table, report)).is_err() || stopped {
                        return;
                    }
                }
            });
        }
        self.lab_job = Some(LabJob {
            pending: phases.len(),
            phases,
            rx,
            commander: name,
            started: web_time::Instant::now(),
        });
    }

    fn start_measure(&mut self, league: bool) {
        if self.measure_job.is_some() {
            return;
        }
        if self.deck.commander.is_none() {
            self.status = "Choose a commander first: cards are measured in your deck.".into();
            return;
        }
        let (db, coll, rules, deck) = (
            self.db.clone(),
            self.coll.clone(),
            self.rules.clone(),
            self.deck.clone(),
        );
        // Enough games to rank cards half a point apart (about +/-0.35 a card).
        let job = crate::playtest::simvalues::PoolJob::new(&deck, &db, &coll, &rules, 8000, league);
        let total = job.size();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let (d, c) = (done.clone(), cancel.clone());
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let on_workers = crate::webjobs::measure(&deck, &coll, &rules, 8000, league, done.clone(), cancel.clone(), tx.clone());
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        let on_workers = false;
        if !on_workers {
            crate::par::spawn(move || {
                let ms = job.run(&rules, &d, &c);
                let _ = tx.send(ms);
            });
        }
        self.measure_job = Some(MeasureJob {
            done,
            total,
            cancel,
            rx,
            started: web_time::Instant::now(),
        });
    }

    fn poll_measure(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.measure_job else { return };
        match job.rx.try_recv() {
            Ok(ms) => {
                let n = ms.len();
                self.db.sim_values.add(ms);
                self.status = match self.db.sim_values.save(&self.data_dir) {
                    Ok(()) => format!(
                        "Measured {} cards by playtests - the builder now weighs these results most (saved to {}).",
                        n,
                        crate::playtest::simvalues::FILE
                    ),
                    Err(e) => format!("Measured {} cards but couldn't save them: {}", n, e),
                };
                self.measure_job = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.measure_job = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(500))
            }
        }
    }

    fn stop_lab(&mut self) {
        if let Some(job) = self.lab_job.take() {
            job.cancel();
        }
    }

    fn poll_lab(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.lab_job else { return };
        // A lab for a commander the deck no longer has is of no use: stop it.
        if self.deck.commander.as_deref() != Some(job.commander.as_str()) {
            self.stop_lab();
            return;
        }
        match job.rx.try_recv() {
            Ok((is_table, Some(report))) => {
                let against = if is_table {
                    "against your next table"
                } else {
                    "against the peer field (decks about as strong as yours)"
                };
                self.status = match &report.best {
                    Some(b) => format!(
                        "Playtest lab {} finished: a combination of {} swaps measured {} win-rate points - see the Playtest Lab tab.",
                        against,
                        b.swaps.len(),
                        crate::lab::pts_se(&b.gain)
                    ),
                    None => format!(
                        "Playtest lab {} finished: no change beat the current build (details on the Playtest Lab tab).",
                        against
                    ),
                };
                if is_table {
                    self.lab_table = Some(report);
                } else {
                    self.lab = Some(report);
                }
                self.lab_show_table = is_table;
                let left = job.pending - 1;
                if left == 0 {
                    self.lab_job = None;
                } else if let Some(j) = &mut self.lab_job {
                    j.pending = left;
                }
            }
            Ok((_, None)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.lab_job = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(300))
            }
        }
    }

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        self.poll_lab(ctx);
        self.poll_measure(ctx);
        self.poll_synergy(ctx);
        self.poll_opt(ctx);
        // A job that crashed on a web worker ends like a stopped one: say it failed.
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        if let Some(what) = crate::webjobs::take_failure() {
            self.status = format!(
                "A background job failed ({}): it was not stopped by you. Its result is missing; the browser console has the error.",
                what
            );
        }
        if let Some(job) = &self.rank_job {
            match job.rx.try_recv() {
                Ok(ranks) => {
                    self.ranking = Some(ranks);
                    self.ranking_key = job.key.clone();
                    self.rank_job = None;
                    // The draft helper judges picks against the top commanders' decks.
                    self.memo.draft = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150))
                }
                Err(_) => self.rank_job = None,
            }
        }
        if let Some(rx) = &self.data_job {
            match rx.try_recv() {
                Ok(msg) => {
                    // The card list may have grown; reload it with the new ratings.
                    if let Ok(mut db) = CardDb::load(&self.data_dir.join("cards.json")) {
                        db.attach_ratings(&self.data_dir);
                        self.db = db;
                    } else {
                        self.db.attach_ratings(&self.data_dir);
                    }
                    self.rev += 1;
                    self.status = msg;
                    self.data_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(300))
                }
                Err(_) => self.data_job = None,
            }
        }
    }

    /// Downloads Playgroup.gg commander stats, EDHREC data and Scryfall tags in the background.
    fn start_data_download(&mut self) {
        if self.data_job.is_some() {
            return;
        }
        let dir = self.data_dir.clone();
        let names: Vec<String> = self
            .db
            .cards
            .iter()
            .filter(|c| c.can_be_commander() && self.coll.owned(&c.name) > 0)
            .map(|c| c.name.clone())
            .collect();
        let force_cards = self.force_card_update;
        self.force_card_update = false;
        let (tx, rx) = std::sync::mpsc::channel();
        // The web version: only Scryfall's tags (its API allows web pages; EDHREC,
        // Playgroup.gg and the card database download stay desktop-only), on a worker.
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        {
            let save_dir = dir.clone();
            let started = crate::webjobs::tags(&self.coll, &self.rules, self.db.league_sets(), move |r| {
                let msg = match r.and_then(|(file, tags)| {
                    crate::tags::save(&save_dir, &file).map(|cards| (cards, tags))
                }) {
                    Ok((cards, tags)) => format!(
                        "Updated - Scryfall tags: {} cards, {} tags (EDHREC and Playgroup.gg ratings update in the desktop app).",
                        cards, tags
                    ),
                    Err(_) => "Scryfall tags unavailable (offline?).".to_string(),
                };
                let _ = tx.send(msg);
            });
            let _ = (names, force_cards);
            if started {
                self.data_job = Some(rx);
                self.status = "Downloading Scryfall tags in the background...".into();
            } else {
                self.status = "Ratings can't be downloaded here (no web workers).".into();
            }
        }
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        crate::par::spawn(move || {
            // New league cards from Scryfall (e.g. Nauctis once released) - only on request.
            let mut parts = Vec::new();
            if force_cards {
                match crate::setdata::update_cards(&dir) {
                    Ok((added, _, missing)) => {
                        parts.push(format!("{} new cards", added));
                        if !missing.is_empty() {
                            parts.push(format!("not released yet: {}", missing.join(", ")));
                        }
                    }
                    Err(_) => parts.push(
                        "Scryfall unavailable (offline?) - card database not updated".to_string(),
                    ),
                }
            }
            let b = match crate::ratings::fetch_playgroup(&dir, &names) {
                Ok(n) => format!("Playgroup.gg: {} commanders", n),
                Err(_) => "Playgroup.gg unavailable".to_string(),
            };
            parts.push(b);
            // EDHREC: card ranks, and a fresh page for each commander you own.
            let c = match CardDb::load(&dir.join("cards.json"))
                .map_err(|e| e.to_string())
                .and_then(|db| crate::edhrec::fetch(&dir, &db, &names, true))
            {
                Ok(f) => format!(
                    "EDHREC: {} cards ranked, {} commander pages{}{}",
                    f.ranks,
                    f.pages,
                    if f.no_page > 0 {
                        format!(" ({} commanders have no page yet)", f.no_page)
                    } else {
                        String::new()
                    },
                    match &f.first_error {
                        Some(e) => format!(
                            " - some pages failed ({}; details in data/edhrec_log.txt)",
                            e
                        ),
                        None => String::new(),
                    }
                ),
                Err(_) => "EDHREC unavailable (offline?)".to_string(),
            };
            parts.push(c);
            let d = match CardDb::load(&dir.join("cards.json"))
                .map_err(|e| e.to_string())
                .and_then(|db| crate::tags::fetch(&dir, &db))
            {
                Ok((cards, tags)) => format!("Scryfall tags: {} cards, {} tags", cards, tags),
                Err(_) => "Scryfall tags unavailable (offline?)".to_string(),
            };
            parts.push(d);
            let _ = tx.send(format!("Updated - {}.", parts.join("; ")));
        });
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        {
            self.data_job = Some(rx);
            self.status = "Downloading card ratings in the background...".into();
        }
    }

    // ------------------------------------------------------------------ playtest lab

    fn lab_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        const GOOD: Color32 = Color32::from_rgb(110, 220, 120);
        const BAD: Color32 = Color32::from_rgb(255, 120, 100);
        const NOTE: Color32 = Color32::from_rgb(255, 190, 110);
        // Coloured when clearly (2+ standard errors) better or worse.
        let gain = |m: &crate::lab::Measure| {
            let t = RichText::new(crate::lab::pts_se(m)).monospace();
            if m.z() > 2.0 {
                t.color(GOOD)
            } else if m.z() < -2.0 {
                t.color(BAD)
            } else {
                t
            }
        };
        let narrow = Self::narrow(ui);
        let mut views = |ui: &mut Ui| {
            for (v, label) in [
                (lab_extra::LabView::Deck, "Deck lab"),
                (lab_extra::LabView::Power, if narrow { "Card power" } else { "Measured card power" }),
                (lab_extra::LabView::Synergy, if narrow { "Synergy" } else { "Card synergy test" }),
                (lab_extra::LabView::Optimise, "Optimise"),
            ] {
                let sel = self.lab_view == v;
                let text = RichText::new(label).size(if narrow { 14.0 } else { 15.0 });
                let text = if sel {
                    text.strong().color(Color32::from_rgb(255, 205, 80))
                } else {
                    text
                };
                if ui.selectable_label(sel, text).clicked() {
                    self.lab_view = v;
                }
            }
        };
        if narrow {
            // The page tab above already says "Lab".
            scroll_row(ui, "lab_views", views);
        } else {
            ui.horizontal_wrapped(|ui| {
                page_title(ui, "Playtest lab");
                ui.separator();
                views(ui);
            });
        }
        match self.lab_view {
            lab_extra::LabView::Power => return self.power_view(ui, acts),
            lab_extra::LabView::Synergy => return self.synergy_view(ui, acts),
            lab_extra::LabView::Optimise => return self.optimize_view(ui, acts),
            lab_extra::LabView::Deck => {}
        }
        home::help(
            ui,
            "Playtests your deck and changed versions of it, and suggests swaps that hold up.",
            "The deck builder picks cards by score, and scores can be wrong. The lab plays your deck and changed versions of it through the same simulated 4-player games, measures what each card and each possible addition is worth, and confirms the best combination on fresh games. Your deck only changes if you apply a suggestion.",
        );
        ui.add_space(4.0);
        let has_cmd = self.deck.commander.is_some();
        if !has_cmd {
            ui.label(RichText::new("Pick a commander in the Deck Builder first - the lab tests the deck you are building.").color(NOTE));
        }
        // One labelled row per job, so the controls read top to bottom instead of wrapping
        // into one long line.
        // Desktop: a two-column grid (label, controls). Phone: each label above its
        // controls, so long rows aren't cut off at the screen edge.
        let narrow = Self::narrow(ui);
        let controls = |ui: &mut Ui| {
            ui.label(RichText::new("Play against").strong()).on_hover_text("Who the lab's games are against");
            ui.horizontal_wrapped(|ui| {
                        let before = self.settings.lab_target;
            let at_table = self.table.next_count(&self.db);
            egui::ComboBox::from_id_salt("lab_target")
                .selected_text(self.settings.lab_target.label())
                .show_ui(ui, |ui| {
                    for t in [LabTarget::League, LabTarget::Table, LabTarget::Both] {
                        ui.selectable_value(&mut self.settings.lab_target, t, t.label());
                    }
                })
                .response
                .on_hover_text(format!(
                    "My next table: the real opponents ticked on Season & Rules > My table ({} decks ready). \
                     Their decks are the fixed opponents of every game, in shuffled seats.",
                    at_table
                ));
            if self.settings.lab_target != before {
                self.save_settings();
            }
            if self.settings.lab_target.table() && at_table == 0 {
                ui.label(RichText::new("no one ticked at your next table yet").color(NOTE));
            }
            });
            ui.end_row();
            ui.label(RichText::new("Test the deck").strong()).on_hover_text("Plays your deck and changed versions of it, and suggests changes");
            ui.horizontal_wrapped(|ui| {
            if let Some(job) = &self.lab_job {
                let f = job.fraction();
                let secs = job.started.elapsed().as_secs_f32();
                let left = if f > 0.03 {
                    format!(" · about {} left", fmt_secs(secs * (1.0 - f) / f))
                } else {
                    String::new()
                };
                ui.add(egui::ProgressBar::new(f).desired_width(ui.available_width().min(360.0)).text(format!(
                    "{} {:.0}%{}",
                    job.stage(),
                    f * 100.0,
                    left
                )));
                if ui.button("Stop").clicked() {
                    acts.push(Action::StopLab);
                }
            } else {
                if ui
                    .add_enabled(has_cmd, egui::Button::new(if WEB { "Run quick lab" } else { "Run quick lab (about 1 min)" }))
                    .on_hover_text(if WEB {
                        "In a browser on a 4-core computer a quick lab took about 7 minutes; a phone is slower. Keep the page open and the screen on. The bar shows the time left once it starts."
                    } else {
                        "Plays your deck and changed versions of it in simulated games and suggests swaps that hold up."
                    })
                    .clicked()
                {
                    acts.push(Action::RunLab(crate::lab::Effort::QUICK));
                }
                if ui
                    .add_enabled(has_cmd, egui::Button::new(if WEB { "Run thorough lab" } else { "Run thorough lab (up to 20 min)" }))
                    .on_hover_text(if WEB {
                        "Several times longer than the quick lab (up to 20 min in the desktop app, longer in a browser). Keep the page open and the screen on. The bar shows the time left once it starts."
                    } else {
                        "More games and more candidate swaps than the quick lab, for a surer answer."
                    })
                    .clicked()
                {
                    acts.push(Action::RunLab(crate::lab::Effort::THOROUGH));
                }
            }
            });
            ui.end_row();
            if WEB && narrow {
                ui.label(
                    RichText::new("In a browser a quick lab takes about 7 minutes on a computer and longer on a phone. Keep the screen on.")
                        .small()
                        .weak(),
                );
            }
            ui.label(RichText::new("Card power").strong()).on_hover_text("Measures each card against a vanilla creature of its cost; the builder trusts these results most");
            ui.horizontal_wrapped(|ui| {
            if let Some(job) = &self.measure_job {
                let f = (job.done.load(std::sync::atomic::Ordering::Relaxed) as f32
                    / job.total.max(1) as f32)
                    .min(1.0);
                let secs = job.started.elapsed().as_secs_f32();
                let left = if f > 0.03 {
                    format!(" · about {} left", fmt_secs(secs * (1.0 - f) / f))
                } else {
                    String::new()
                };
                ui.add(egui::ProgressBar::new(f).desired_width(ui.available_width().min(300.0)).text(format!(
                    "Measuring card power {:.0}%{}",
                    f * 100.0,
                    left
                )));
                if ui.button("Stop measuring").clicked() {
                    acts.push(Action::StopMeasure);
                }
            } else {
                if ui
                    .add_enabled(has_cmd, egui::Button::new("Measure card power"))
                    .on_hover_text("Playtests every card in your deck and every other spell you own, each against a vanilla creature of its cost. The builder then weighs these results most.")
                    .clicked()
                {
                    acts.push(Action::Measure(false));
                }
                if ui
                    .add_enabled(has_cmd, egui::Button::new("... and in every league deck"))
                    .on_hover_text("Also measures the cards of every simulated league opponent's deck: a card's power across many decks and commanders, and how consistent it is.")
                    .clicked()
                {
                    acts.push(Action::Measure(true));
                }
            }
            });
            ui.end_row();
            ui.label(RichText::new("Automatically").strong()).on_hover_text("A lab run started for you when the commander changes or the deck is auto-built");
            ui.horizontal_wrapped(|ui| {
            ui.label(if narrow { "After a new commander or auto-build:" } else { "When I pick a commander or auto-build, run" });
            let before = self.settings.lab_auto;
            egui::ComboBox::from_id_salt("lab_auto")
                .selected_text(self.settings.lab_auto.label())
                .show_ui(ui, |ui| {
                    for a in [LabAuto::Thorough, LabAuto::Quick, LabAuto::Off] {
                        ui.selectable_value(&mut self.settings.lab_auto, a, a.label());
                    }
                });
            if self.settings.lab_auto != before {
                self.save_settings();
            }
            });
            ui.end_row();
            ui.label("");
            if ui
                .checkbox(&mut self.settings.refine_auto, "After auto-build, refine the deck by playtests and apply what clearly wins")
                .on_hover_text("Auto-build drafts a deck from card values in an instant; then a playtest search (up to about 10 minutes, in the background) tries swaps from your pool and applies the ones that win on fresh games. Undo goes back to the draft.")
                .changed()
            {
                self.save_settings();
            }
            ui.end_row();
        };
        if narrow {
            ui.vertical(controls);
        } else {
            egui::Grid::new("lab_controls").num_columns(2).spacing([14.0, 8.0]).show(ui, controls);
        }
        ui.separator();
        if self.lab.is_some() && self.lab_table.is_some() {
            ui.horizontal(|ui| {
                ui.label("Results against:");
                ui.selectable_value(&mut self.lab_show_table, false, "Peer field");
                ui.selectable_value(&mut self.lab_show_table, true, "My next table");
            });
        }
        let show_table = match (&self.lab, &self.lab_table) {
            (Some(_), Some(_)) => self.lab_show_table,
            (None, Some(_)) => true,
            _ => false,
        };
        let r = if show_table {
            &self.lab_table
        } else {
            &self.lab
        };
        if show_table {
            let names: Vec<String> = self.table.next_names(&self.db);
            ui.label(
                RichText::new(format!("Against your next table: {}", names.join(", ")))
                    .strong()
                    .color(Color32::from_rgb(150, 200, 255)),
            );
        }
        let Some(r) = r else {
            ui.label(if self.lab_job.is_some() {
                "Playtesting in the background - you can keep building meanwhile."
            } else if self.deck.commander.is_none() {
                "Choose a commander (Commanders tab) and the lab starts by itself."
            } else {
                "No report yet: run the lab above."
            });
            return;
        };
        let current = r.fits(&self.deck);
        let applied = r
            .best
            .as_ref()
            .is_some_and(|b| b.deck.cards == self.deck.cards);
        let mins = (r.seconds / 60.0).floor();
        ui.label(
            RichText::new(format!(
                "{} - the tested deck won {:.1}% of {} games (25% = even) · {} lab, {} games in {}m {:02}s",
                r.commander,
                r.base_win * 100.0,
                r.base_games,
                r.effort.name,
                r.games,
                mins,
                (r.seconds - mins * 60.0).round() as u32
            ))
            .strong(),
        );
        for n in &r.notes {
            ui.label(RichText::new(n.as_str()).color(NOTE));
        }
        if !current && !applied {
            ui.label(
                RichText::new("Your deck has changed since this report - run the lab again to test the new list.")
                    .color(NOTE),
            );
        }
        ScrollArea::vertical()
            .id_salt("lab_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Best combination.
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match &r.best {
                        Some(b) => {
                            ui.label(
                                RichText::new(format!(
                                    "Best combination the playtests support: {} win-rate points",
                                    crate::lab::pts_se(&b.gain)
                                ))
                                .heading()
                                .color(GOOD),
                            );
                            ui.label(format!(
                                "Confirmed on {} fresh games (not the ones that found it). Each swap's number is the combination with it minus without it.",
                                b.gain.games
                            ));
                            egui::Grid::new("lab_best").striped(true).show(ui, |ui| {
                                for (s, m) in &b.swaps {
                                    ui.label("cut");
                                    if ui.link(s.cut.as_str()).clicked() {
                                        acts.push(Action::Select(s.cut.clone()));
                                    }
                                    ui.label("add");
                                    if ui.link(s.add.as_str()).clicked() {
                                        acts.push(Action::Select(s.add.clone()));
                                    }
                                    ui.label(gain(m));
                                    ui.end_row();
                                }
                            });
                            ui.horizontal(|ui| {
                                if applied {
                                    ui.label(RichText::new("Applied to your deck (Undo takes it back).").color(GOOD));
                                } else {
                                    let ok = current;
                                    let resp = ui.add_enabled(ok, egui::Button::new("Apply best combination"));
                                    if resp.clicked() {
                                        acts.push(Action::ApplyDeck(
                                            b.deck.clone(),
                                            format!(
                                                "Applied the lab's best combination ({} win-rate points). Undo takes it back.",
                                                crate::lab::pts_se(&b.gain)
                                            ),
                                        ));
                                    }
                                    if !ok {
                                        let _ = resp.on_disabled_hover_text("Your deck changed since the lab ran.");
                                    }
                                }
                            });
                        }
                        None => {
                            ui.label(RichText::new("No change beats the current build.").heading());
                            if let Some(c) = &r.rejected {
                                let list: Vec<String> = c
                                    .swaps
                                    .iter()
                                    .map(|(s, _)| format!("{} -> {}", s.cut, s.add))
                                    .collect();
                                ui.label(format!(
                                    "The best try ({}) measured {} points on {} fresh games - not clearly better (needs 2 standard errors).",
                                    list.join(", "),
                                    crate::lab::pts_se(&c.gain),
                                    c.gain.games
                                ));
                            }
                        }
                    }
                });
                ui.add_space(6.0);
                if !r.colors.is_empty() {
                    ui.label(RichText::new("Colour sets").strong());
                    ui.label(
                        RichText::new(format!(
                            "The deck rebuilt by auto-build in each colour set, {} games each against the same opponents and seats.",
                            r.colors[0].games
                        ))
                        .small()
                        .weak(),
                    );
                    egui::Grid::new("lab_colors").striped(true).show(ui, |ui| {
                        for c in &r.colors {
                            ui.label(RichText::new(c.colors.to_string()).monospace().strong());
                            ui.label(format!("won {:.1}%", c.win * 100.0));
                            if c.current {
                                ui.label("the tested deck");
                                ui.label("");
                            } else {
                                ui.label(gain(&c.vs_current));
                                if small_btn(ui, "Use this build")
                                    .on_hover_text("Replace the deck with this colour set's auto-build (Undo takes it back)")
                                    .clicked()
                                {
                                    acts.push(Action::ApplyDeck(
                                        c.deck.clone(),
                                        format!("Rebuilt in {}. Undo takes it back.", c.colors),
                                    ));
                                }
                            }
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                }
                if !r.packages.is_empty() {
                    ui.label(RichText::new("Packages").strong());
                    ui.label(
                        RichText::new(
                            "Each group measured as a whole: all its cards replaced at once by the best bench cards of another kind. One card at a time, a group's worth hides in the noise. A group clearly worth having keeps its cards: they are only swapped like for like.",
                        )
                        .small()
                        .weak(),
                    );
                    egui::Grid::new("lab_packages").striped(true).show(ui, |ui| {
                        for p in &r.packages {
                            ui.label(p.label);
                            ui.label(format!("{} cards", p.cards));
                            ui.label(gain(&p.worth));
                            ui.label(
                                RichText::new(if p.protected { "kept together" } else { "" })
                                    .small()
                                    .weak(),
                            );
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                }
                if !r.lands.is_empty() {
                    ui.label(RichText::new("Land count").strong());
                    ui.label(
                        RichText::new(format!(
                            "A check of its own: the deck has {} lands, the league's goal is {}.",
                            r.land_count, r.land_goal
                        ))
                        .small()
                        .weak(),
                    );
                    egui::Grid::new("lab_lands").striped(true).show(ui, |ui| {
                        for l in &r.lands {
                            ui.label(format!("{} lands", l.lands));
                            ui.label(gain(&l.gain));
                            ui.label(
                                RichText::new(format!(
                                    "cut {}, add {}{}",
                                    l.swap.cut,
                                    l.swap.add,
                                    if l.past_goal {
                                        " (measured only, not a swap to make)"
                                    } else {
                                        ""
                                    }
                                ))
                                .small()
                                .weak(),
                            );
                            ui.end_row();
                        }
                    });
                    if let Some(n) = &r.mana_note {
                        ui.label(RichText::new(format!("Mana base: {}", n)).small());
                    }
                    ui.add_space(6.0);
                }
                let repl = r.worth.first().map(|w| w.replacement.clone()).unwrap_or_default();
                egui::CollapsingHeader::new(RichText::new("What each card is worth").strong())
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Win-rate points lost when one copy is replaced by the best card left on your bench ({}), {} games each. \
                                 Dead weight: replacing it helped, clearly more than replacing a typical card of the deck. \
                                 Score: the deck builder's estimate.",
                                repl,
                                r.worth.first().map_or(0, |w| w.worth.games)
                            ))
                            .small()
                            .weak(),
                        );
                        egui::Grid::new("lab_worth").striped(true).show(ui, |ui| {
                            for w in &r.worth {
                                ui.label(gain(&w.worth));
                                let name = if w.copies > 1 {
                                    format!("{} (1 of {})", w.name, w.copies)
                                } else {
                                    w.name.clone()
                                };
                                if ui.link(name).clicked() {
                                    acts.push(Action::Select(w.name.clone()));
                                }
                                ui.label(RichText::new(format!("score {:.1}", w.heuristic)).weak());
                                if w.dead_weight {
                                    ui.label(RichText::new("dead weight").color(BAD));
                                } else {
                                    ui.label("");
                                }
                                ui.end_row();
                            }
                        });
                    });
                egui::CollapsingHeader::new(RichText::new("Additions from your pool").strong())
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "The best-scoring cards you could add, each tried in place of the least valuable cards; the best place is shown. {} games each.",
                                r.additions.first().map_or(0, |a| a.gain.games)
                            ))
                            .small()
                            .weak(),
                        );
                        egui::Grid::new("lab_adds").striped(true).show(ui, |ui| {
                            for a in &r.additions {
                                ui.label(gain(&a.gain));
                                if ui.link(a.add.as_str()).clicked() {
                                    acts.push(Action::Select(a.add.clone()));
                                }
                                ui.label(RichText::new(format!("for {}", a.cut)).weak());
                                ui.label(RichText::new(format!("score {:.1}", a.heuristic)).weak());
                                ui.end_row();
                            }
                        });
                    });
                egui::CollapsingHeader::new("How to read this").show(ui, |ui| {
                    ui.label(
                        "Numbers are win-rate points (+2.0 = the deck wins 2% more of its games) ± one standard error. \
                         Each change is paired: the deck and the changed deck play exactly the same games (same opponents, \
                         seats and shuffles), so the games only differ once the changed card shows up - much less noise than \
                         comparing two separate win rates. Anything within about ±2 standard errors could be luck. \
                         Card worths and additions are screening numbers; the best combination is re-measured on fresh games, \
                         because the best of many noisy screens tends to be the luckiest one.",
                    );
                });
            });
    }

    fn commanders_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        if self.ranking.is_none() || self.ranking_key != self.ranking_key() {
            self.start_ranking();
        }
        ui.horizontal_wrapped(|ui| {
            page_title(ui, "Your possible commanders");
            if let Some(job) = &self.rank_job {
                let done = job.done.load(std::sync::atomic::Ordering::Relaxed);
                let f = done as f32 / job.total.max(1) as f32;
                let secs = job.started.elapsed().as_secs_f32();
                // A time estimate once enough is done to make one (the first decks are slow).
                let left = if f >= 0.1 && secs > 10.0 {
                    format!(" · about {} left", fmt_secs(secs * (1.0 - f) / f))
                } else {
                    String::new()
                };
                // Nothing done yet (the first decks take a while, about a minute in a
                // browser): say it has started rather than sit at 0.
                let text = if done == 0 {
                    format!("starting: building {} test decks...", job.total)
                } else {
                    format!("building test decks {}/{}{}", done, job.total, left)
                };
                ui.add(
                    egui::ProgressBar::new(f)
                        .desired_width(ui.available_width().min(300.0))
                        .animate(done == 0)
                        .text(text),
                );
            }
        });
        home::help(
            ui,
            "Your possible commanders, ranked by the deck each makes from your pool.",
            "Each commander is ranked by the full deck auto-build makes from your pool, graded on eight parts and playtested in simulated 4-player games. Mono-colour commanders are also tried with The Prismatic Piper adding their two most promising colours. Scores run 0-100: 50 is your middle option.",
        );
        let narrow = Self::narrow(ui);
        let mut update = false;
        text_row(ui, |ui| {
            let data = if self.db.edhrec.is_empty() && cfg!(target_arch = "wasm32") {
                // The web version can't download EDHREC (only Scryfall tags), so don't send
                // the user to a button that won't fetch it.
                RichText::new("EDHREC ratings are in the desktop app only; this ranking uses your pool and playtests.")
                    .weak()
            } else if self.db.edhrec.is_empty() {
                RichText::new("No EDHREC data yet - press Update ratings.")
                    .color(Color32::from_rgb(255, 190, 110))
            } else {
                RichText::new(format!(
                    "EDHREC data from {} ({} cards ranked, {} commander pages)",
                    self.db.edhrec.fetched,
                    self.db.edhrec.ranked_cards(),
                    self.db.edhrec.commander_count()
                ))
                .color(Color32::from_rgb(150, 220, 150))
            };
            ui.label(data);
            ui.label(
                RichText::new(format!(
                    "· Playgroup.gg records for {} commanders",
                    self.db.commander_stats.len()
                ))
                .weak(),
            );
            // On a phone the button gets its own line (beside wrapped text it sat over
            // the line above).
            if !narrow {
                update |= ui
                    .add_enabled(self.data_job.is_none(), egui::Button::new(UPDATE_RATINGS))
                    .clicked();
            }
        });
        if narrow {
            update |= ui
                .add_enabled(self.data_job.is_none(), egui::Button::new(UPDATE_RATINGS))
                .clicked();
        }
        if update {
            self.start_data_download();
        }
        let mut weights_changed = false;
        ui.collapsing("How much each part matters", |ui| {
            ui.label(RichText::new("Drag a weight to change the ranking.").weak());
            let w = &mut self.settings.weights;
            egui::Grid::new("weights").show(ui, |ui| {
                for (label, value, help) in [
                    ("Cards", &mut w.cards, "average strength of the deck's spells (roles, synergy, EDHREC rank, 4-player value)"),
                    ("Curve", &mut w.curve, "mana curve vs. the commander's plan (aggro decks want it lower, big-mana decks higher)"),
                    ("Creatures", &mut w.creatures, "creature count vs. the plan (e.g. 18-24 aggro, 15-20 midrange, 9-14 spells)"),
                    ("Interaction", &mut w.interaction, "removal (board wipes count extra) and card draw vs. the plan"),
                    ("Mana", &mut w.mana, "simulated hands: keepable, commander cast on time"),
                    ("Commander", &mut w.commander, "the commander card itself: Playgroup.gg win rate, abilities, cost"),
                    ("Playtest", &mut w.playtest, "win rate in simulated 4-player games vs. decks from simulated league pools"),
                    ("EDHREC", &mut w.edhrec, "how much of the deck is what EDHREC players run with this commander, and its popularity there"),
                ] {
                    ui.label(label);
                    weights_changed |= ui.add(egui::Slider::new(value, 0.0..=3.0).step_by(0.1)).changed();
                    ui.label(RichText::new(help).small().weak());
                    ui.end_row();
                }
            });
            if ui.button("Reset to defaults").clicked() {
                *w = crate::ranking::Weights::default();
                weights_changed = true;
            }
        });
        if weights_changed {
            let w = self.settings.weights;
            if let Some(r) = &mut self.ranking {
                r.reweigh(&w);
            }
            self.save_settings();
        }
        let Some(ranks) = self.ranking.clone() else {
            ui.label("Working out the rankings...");
            return;
        };
        if !ranks.missing.is_empty() {
            ui.label(
                RichText::new(format!(
                    "Incomplete: {} commander{} weren't ranked (a background job failed): {}. Reload the page to rank again.",
                    ranks.missing.len(),
                    if ranks.missing.len() == 1 { "" } else { "s" },
                    ranks.missing.join(", ")
                ))
                .color(egui::Color32::from_rgb(255, 120, 100)),
            );
        }
        if ranks.singleton.is_some() {
            ui.label(
                RichText::new(
                    "\"Singleton\" shows where each commander lands once singleton starts (Session 6), using today's pool.",
                )
                .small()
                .weak(),
            );
        }
        let groups: Vec<Vec<crate::ranking::Evaluation>> =
            crate::ranking::best_per_commander(&ranks.now)
                .into_iter()
                .map(|g| g.into_iter().cloned().collect())
                .collect();
        ScrollArea::vertical()
            .id_salt("cmd_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Min).with_main_wrap(true), |ui| {
                    ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
                    for (rank, group) in groups.iter().enumerate() {
                        let e = &group[0];
                        let Some(card) = self.card(&e.commander).cloned() else {
                            continue;
                        };
                        ui.allocate_ui(vec2(230.0, 640.0), |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(220.0);
                                let current =
                                    self.deck.commander.as_deref() == Some(e.commander.as_str());
                                let resp = self.show_card(
                                    ui,
                                    CardLook {
                                        card: &card,
                                        width: 200.0,
                                        image: None,
                                        badge: Some(format!("#{}", rank + 1)),
                                        dimmed: false,
                                        selected: current,
                                    },
                                );
                                if resp.clicked() {
                                    acts.push(Action::Select(e.commander.clone()));
                                }
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:.0}", e.total))
                                            .size(22.0)
                                            .strong()
                                            .color(Color32::from_rgb(255, 205, 80)),
                                    )
                                    .on_hover_text("Out of 100; 50 = your middle option");
                                    ui.vertical(|ui| {
                                        if let Some(c) = e.piper {
                                            ui.label(
                                                RichText::new(format!(
                                                    "+ The Prismatic Piper ({})",
                                                    c
                                                ))
                                                .small()
                                                .color(Color32::from_rgb(200, 170, 255)),
                                            );
                                        }
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("plays").small());
                                            identity_dots(ui, e.plays, 12.0);
                                            ui.label(RichText::new(e.archetype.label()).small().weak());
                                        });
                                        if let Some((place, score)) = ranks.singleton_place(&e.commander) {
                                            let moved = place as i64 - (rank as i64 + 1);
                                            let color = if moved > 0 {
                                                Color32::from_rgb(230, 140, 110)
                                            } else if moved < 0 {
                                                Color32::from_rgb(140, 210, 140)
                                            } else {
                                                Color32::GRAY
                                            };
                                            ui.label(
                                                RichText::new(format!("Singleton: #{} ({:.0})", place, score))
                                                    .small()
                                                    .color(color),
                                            )
                                            .on_hover_text("Where this commander ranks once singleton starts (Session 6), with your current pool");
                                        }
                                    });
                                });
                                // Part bars on the common scale: green above your average option, red below.
                                for (label, v) in
                                    crate::ranking::Parts::LABELS.iter().zip(e.scaled)
                                {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("{:<11}", label))
                                                .monospace()
                                                .size(11.0),
                                        );
                                        let (rect, _) = ui
                                            .allocate_exact_size(vec2(110.0, 10.0), Sense::hover());
                                        let mid = rect.left() + 30.0;
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::from(2.0),
                                            Color32::from_gray(45),
                                        );
                                        let len = (v.abs() * 22.0).min(if v >= 0.0 {
                                            80.0
                                        } else {
                                            30.0
                                        });
                                        let bar = if v >= 0.0 {
                                            egui::Rect::from_min_max(
                                                pos2(mid, rect.top()),
                                                pos2(mid + len, rect.bottom()),
                                            )
                                        } else {
                                            egui::Rect::from_min_max(
                                                pos2(mid - len, rect.top()),
                                                pos2(mid, rect.bottom()),
                                            )
                                        };
                                        ui.painter().rect_filled(
                                            bar,
                                            CornerRadius::from(2.0),
                                            if v >= 0.0 {
                                                Color32::from_rgb(90, 190, 110)
                                            } else {
                                                Color32::from_rgb(220, 90, 80)
                                            },
                                        );
                                        ui.label(RichText::new(format!("{:+.1}", v)).small());
                                    });
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "{} creatures · {} removal · {} draw · {:.0}% keepable",
                                        e.creatures,
                                        e.removal,
                                        e.draw,
                                        e.keepable * 100.0
                                    ))
                                    .small(),
                                );
                                if group.len() > 1 {
                                    let others: Vec<String> = group[1..]
                                        .iter()
                                        .map(|o| match o.piper {
                                            Some(c) => format!("+Piper({}) {:.0}", c, o.total),
                                            None => format!("alone {:.0}", o.total),
                                        })
                                        .collect();
                                    ui.label(
                                        RichText::new(format!("Also: {}", others.join(" · ")))
                                            .small()
                                            .weak(),
                                    );
                                }
                                egui::CollapsingHeader::new(RichText::new("Why?").small())
                                    .id_salt(("why", &e.commander))
                                    .show(ui, |ui| {
                                        for n in &e.notes {
                                            ui.label(RichText::new(format!("• {}", n)).small());
                                        }
                                    });
                                ui.horizontal(|ui| {
                                    if ui
                                        .button("Build")
                                        .on_hover_text("Build this exact deck")
                                        .clicked()
                                    {
                                        acts.push(Action::AutoBuild(e.commander.clone(), e.piper));
                                    }
                                    if ui
                                        .button("Set")
                                        .on_hover_text("Make this your commander and build by hand")
                                        .clicked()
                                    {
                                        acts.push(Action::SetCommander(e.commander.clone()));
                                        if let Some(c) = e.piper {
                                            acts.push(Action::PiperColor(c));
                                        }
                                        self.tab = Tab::Build;
                                    }
                                });
                            });
                        });
                    }
                });
            });
    }

    // ------------------------------------------------------------------ draft

    fn name_search(
        &self,
        ui: &mut Ui,
        query_id: &str,
        query: &mut String,
        whole_set: bool,
    ) -> Option<String> {
        let mut chosen = None;
        let resp = ui.add(
            egui::TextEdit::singleline(query)
                .id_salt(query_id)
                .hint_text("Type a card name…")
                .desired_width(320.0),
        );
        let q = crate::db::normalize(query);
        if q.len() >= 2 {
            let hits: Vec<&Card> = self
                .db
                .cards
                .iter()
                .filter(|c| !c.is_basic() && (whole_set || self.coll.owned(&c.name) > 0))
                .filter(|c| crate::db::normalize(&c.name).contains(&q))
                .take(10)
                .collect();
            for c in hits {
                ui.horizontal(|ui| {
                    if ui.button("Add").clicked() {
                        chosen = Some(c.name.clone());
                    }
                    ui.label(
                        RichText::new(&c.name)
                            .color(cards::lighten_for_text(cards::frame_color(c))),
                    );
                    cost_widget(ui, &c.mana_cost, 14.0);
                    ui.label(
                        RichText::new(format!("{} · {}", c.set, c.rarity))
                            .small()
                            .weak(),
                    );
                });
            }
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Lookup::Found(c) = self.db.lookup(query) {
                    chosen = Some(c.name.clone());
                }
            }
        }
        chosen
    }

    fn draft_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        page_title(ui, "Draft helper");
        home::help(
            ui,
            "At a draft, add the cards in the pack to see which to take.",
            "Cards are ranked for your deck: fit with your commander first, then trade value (VP) and raw strength - worth taking so a table-mate doesn't get it.",
        );
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(380.0);
                ui.label(RichText::new("Add a card from the pack").strong());
                let mut q = std::mem::take(&mut self.draft_query);
                if let Some(n) = self.name_search(ui, "draft_q", &mut q, true) {
                    acts.push(Action::DraftAdd(n));
                    q.clear();
                }
                self.draft_query = q;
                ui.add_space(8.0);
                if ui.add_enabled(!self.draft_pack.is_empty(), egui::Button::new("Clear pack")).clicked() {
                    self.draft_pack.clear();
                }
                ui.label(RichText::new(format!("{} cards in this pack", self.draft_pack.len())).small());
                if self.deck.commander.is_none() {
                    let text = if self.rank_job.is_some() {
                        "No commander chosen: working out your best commanders (see the Commanders tab), then picks are judged against their decks."
                    } else {
                        "No commander chosen, so cards are judged against the decks of your three best-ranked commanders."
                    };
                    ui.label(RichText::new(text).small().weak());
                }
            });
            ui.separator();
            if self.deck.commander.is_none() && (self.ranking.is_none() || self.ranking_key != self.ranking_key()) {
                self.start_ranking();
            }
            let stale = self.memo.draft.as_ref().is_none_or(|(pack, _)| *pack != self.draft_pack);
            if stale {
                let pack: Vec<&Card> = self.draft_pack.iter().filter_map(|n| self.db.get(n)).collect();
                let options: Vec<Deck> = match (&self.deck.commander, &self.ranking) {
                    (None, Some(r)) => crate::ranking::best_per_commander(&r.now)
                        .iter()
                        .take(3)
                        .map(|g| g[0].deck.clone())
                        .collect(),
                    _ => Vec::new(),
                };
                let ranked = league::rank_pack(&pack, &self.deck, &self.db, &self.coll, &self.rules, &options)
                    .into_iter()
                    .map(|p| (p.card.clone(), p.total, p.fit, p.vp, p.reasons))
                    .collect();
                self.memo.draft = Some((self.draft_pack.clone(), ranked));
            }
            let picks: Vec<(Card, f32, f32, u32, Vec<String>)> =
                self.memo.draft.as_ref().map(|(_, r)| r.clone()).unwrap_or_default();
            ScrollArea::vertical().id_salt("draft_scroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Min).with_main_wrap(true), |ui| {
                    ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
                    for (rank, (card, total, fit, vp, why)) in picks.iter().enumerate() {
                        ui.allocate_ui(vec2(190.0, 420.0), |ui| {
                            ui.vertical(|ui| {
                                                                let resp = self.show_card(
                                    ui,
                                    CardLook {
                                        card,
                                        width: 180.0,
                                        image: None,
                                        badge: Some(if rank == 0 { "Pick #1".into() } else { format!("#{}", rank + 1) },
                                ),
                                        dimmed: false,
                                        selected: rank == 0,
                                    },
                                );
                                if resp.clicked() {
                                    acts.push(Action::Select(card.name.clone()));
                                }
                                ui.label(RichText::new(format!("Score {:.1} · fit {:.1} · {} VP", total, fit, vp)).strong().small());
                                // What the card would do in the deck, and its playtested power.
                                if !card.is_land() {
                                    let jobs = crate::cohesion::jobs(card);
                                    let cat = crate::cohesion::category(card);
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                                        ui.painter().rect_filled(r, CornerRadius::same(2), category_color(cat));
                                        ui.label(
                                            RichText::new(if jobs.is_empty() {
                                                "No job: filler".to_string()
                                            } else {
                                                jobs.iter().map(|j| j.label()).collect::<Vec<_>>().join(", ")
                                            })
                                            .small()
                                            .color(if jobs.is_empty() {
                                                Color32::from_rgb(255, 160, 90)
                                            } else {
                                                Color32::from_gray(210)
                                            }),
                                        );
                                    });
                                    if let Some(p) = self.db.sim_values.power(&card.name) {
                                        ui.label(RichText::new(format!("Playtested {:+.1} ± {:.1} ({} deck{})", p.value, p.se, p.decks, if p.decks == 1 { "" } else { "s" })).small())
                                            .on_hover_text("Win-rate points over a plain 3-mana creature, measured in simulated games");
                                    }
                                }
                                for w in why.iter().take(4) {
                                    ui.label(RichText::new(format!("• {}", w)).small());
                                }
                                ui.horizontal(|ui| {
                                    if ui.button("I took it").on_hover_text("Adds it to your pool").clicked() {
                                        acts.push(Action::DraftTook(card.name.clone()));
                                    }
                                    if ui.button("x").on_hover_text("Remove from the pack").clicked() {
                                        if let Some(i) = self.draft_pack.iter().position(|n| *n == card.name) {
                                            acts.push(Action::DraftRemove(i));
                                        }
                                    }
                                });
                            });
                        });
                    }
                });
            });
        });
    }

    // ------------------------------------------------------------------ trades & VP

    fn trade_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        page_title(ui, "Trades & Value Points");
        // Two columns, or one under the other on a phone.
        let left = |this: &mut GuiApp, ui: &mut Ui, acts: &mut Vec<Action>| {
            ui.label(RichText::new("Trade-in plan for this round").strong().size(16.0));
            ui.label("Each round you must trade in at least 10 VP; any shortfall becomes debt. Only spare copies are suggested - cards in your deck are kept.");
            ui.horizontal_wrapped(|ui| {
                ui.label("Target VP");
                ui.add(egui::DragValue::new(&mut this.trade_target).range(1..=60));
                ui.label("Planning to claim:");
                ui.selectable_value(&mut this.trade_need, 0, "Nothing rare");
                ui.selectable_value(&mut this.trade_need, 1, "A rare");
                ui.selectable_value(&mut this.trade_need, 2, "A mythic");
            });
            let need = match this.trade_need {
                1 => Some("rare"),
                2 => Some("mythic"),
                _ => None,
            };
            let key = (this.trade_target, this.trade_need);
            if this.memo.trade.as_ref().is_none_or(|(k, _)| *k != key) {
                let plan = league::plan_trade_in(&this.deck, &this.db, &this.coll, &this.rules, this.trade_target, need)
                    .into_iter()
                    .map(|t| (t.card.clone(), t.copies, t.vp, t.why))
                    .collect();
                this.memo.trade = Some((key, plan));
            }
            let plan: Vec<(Card, u32, u32, String)> =
                this.memo.trade.as_ref().map(|(_, p)| p.clone()).unwrap_or_default();
            let total: u32 = plan.iter().map(|p| p.2).sum();
            ui.label(
                RichText::new(format!("Plan: {} VP", total))
                    .strong()
                    .color(if total >= this.trade_target { Color32::from_rgb(130, 220, 130) } else { Color32::from_rgb(255, 150, 110) }),
            );
            if need.is_some() {
                ui.label(RichText::new("Rarity floor: claiming a rare needs a rare traded in; a mythic needs a mythic or two rares.").small());
            }
            // ---- This round: budget, claims and balance in one place.
            home::card(ui, "This round's budget", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Games won since last round");
                    ui.add(egui::DragValue::new(&mut this.trade_wins).range(0..=10))
                        .on_hover_text("Each win is worth 5 VP this round");
                });
                let bonus = this.trade_wins * 5;
                let mut cost = 0u32;
                let mut remove = None;
                let rares_in = plan.iter().filter(|p| p.0.rarity.eq_ignore_ascii_case("rare")).map(|p| p.1).sum::<u32>();
                let mythics_in = plan.iter().filter(|p| p.0.rarity.eq_ignore_ascii_case("mythic")).map(|p| p.1).sum::<u32>();
                let mut floor_note = None;
                ui.label(RichText::new("Claims").strong());
                if this.trade_claims.is_empty() {
                    ui.label(RichText::new("None yet - add cards below.").weak());
                }
                for (i, name) in this.trade_claims.iter().enumerate() {
                    let Some(c) = this.db.get(name) else { continue };
                    let vp = league::vp_value(c) * 2;
                    cost += vp;
                    ui.horizontal(|ui| {
                        if small_btn(ui, "x").on_hover_text("Remove this claim").clicked() {
                            remove = Some(i);
                        }
                        ui.label(format!("{} VP", vp));
                        ui.label(name.as_str());
                        ui.label(RichText::new(&c.rarity).small().weak());
                    });
                    if c.rarity.eq_ignore_ascii_case("rare") && rares_in + mythics_in == 0 {
                        floor_note = Some("A rare claim needs a rare traded in this round: your plan has none.");
                    }
                    if c.rarity.eq_ignore_ascii_case("mythic") && mythics_in == 0 && rares_in < 2 {
                        floor_note = Some("A mythic claim needs a mythic or two rares traded in this round.");
                    }
                }
                if let Some(i) = remove {
                    this.trade_claims.remove(i);
                }
                ui.add(
                    egui::TextEdit::singleline(&mut this.trade_claim_query)
                        .hint_text("Add a claim: type a card name...")
                        .desired_width(260.0),
                );
                let q = crate::db::normalize(&this.trade_claim_query);
                if q.len() >= 2 {
                    let gone = crate::upgrades::unavailable(&this.data_dir);
                    let matches: Vec<String> = this
                        .db
                        .cards
                        .iter()
                        .filter(|c| crate::db::normalize(&c.name).contains(&q))
                        .filter(|c| !gone.iter().any(|g| g.eq_ignore_ascii_case(&c.name)))
                        .take(6)
                        .map(|c| c.name.clone())
                        .collect();
                    ui.horizontal_wrapped(|ui| {
                        for m in matches {
                            if small_btn(ui, &m).clicked() {
                                this.trade_claims.push(m);
                                this.trade_claim_query.clear();
                            }
                        }
                    });
                }
                ui.add_space(4.0);
                let have = total + bonus;
                let balance = have as i64 - cost as i64;
                ui.label(format!("Trade-ins {} VP + wins {} VP = {} VP · claims {} VP", total, bonus, have, cost));
                ui.label(
                    RichText::new(if balance < 0 {
                        format!("Short by {} VP: add trade-ins or drop a claim.", -balance)
                    } else if balance > 0 {
                        format!("{} VP unspent - VP doesn't carry over, so add a claim or trade in less.", balance)
                    } else {
                        "Balanced: every VP is spent.".to_string()
                    })
                    .strong()
                    .color(if balance == 0 {
                        Color32::from_rgb(130, 220, 140)
                    } else {
                        Color32::from_rgb(255, 190, 110)
                    }),
                );
                if total < 10 {
                    ui.label(RichText::new("Trade-ins are under the 10 VP weekly minimum (the shortfall becomes debt).").color(Color32::from_rgb(255, 150, 110)));
                }
                if let Some(n) = floor_note {
                    ui.label(RichText::new(n).color(Color32::from_rgb(255, 150, 110)));
                }
            });
            ui.add_space(6.0);
            // Fixed-width cells in rows that fit the column: a long note under one card used to
            // widen the row past the column and draw the cards over the Values list.
            let cell = 150.0;
            let per_row = ((ui.available_width() + 8.0) / (cell + 8.0)).floor().max(1.0) as usize;
            ScrollArea::vertical().id_salt("trade_plan").auto_shrink([false, true]).show(ui, |ui| {
                for row in plan.chunks(per_row) {
                    ui.horizontal_top(|ui| {
                        for (card, copies, vp, why) in row {
                            ui.allocate_ui_with_layout(vec2(cell, 0.0), Layout::top_down(Align::Min), |ui| {
                                ui.set_width(cell);
                                let resp = this.show_card(
                                    ui,
                                    CardLook { card, width: 130.0, image: None, badge: Some(format!("{} VP", vp)), dimmed: false, selected: false },
                                );
                                if resp.clicked() {
                                    acts.push(Action::Select(card.name.clone()));
                                }
                                ui.add(egui::Label::new(RichText::new(format!("{}x · {}", copies, why)).small()).wrap());
                            });
                        }
                    });
                    ui.add_space(6.0);
                }
                if plan.is_empty() {
                    ui.label(RichText::new("No spare cards to trade in.").weak());
                }
            });

        };
        let right = |this: &mut GuiApp, ui: &mut Ui| {
            let total_vp: u32 = this
                .coll
                .counts
                .iter()
                .filter_map(|(n, c)| this.db.get(n).map(|x| league::vp_value(x) * c))
                .sum();
            ui.label(RichText::new("Values").strong().size(16.0));
            ui.label(format!("Your whole pool is worth {} VP if traded in.", total_vp));
            egui::Grid::new("vp_grid").striped(true).show(ui, |ui| {
                ui.label("Mythic");
                ui.label("8 VP in · 16 VP to claim");
                ui.end_row();
                ui.label("Rare");
                ui.label("4 VP in · 8 VP to claim");
                ui.end_row();
                ui.label("Uncommon");
                ui.label("2 VP in · 4 VP to claim");
                ui.end_row();
                ui.label("Common");
                ui.label("1 VP in · 2 VP to claim");
                ui.end_row();
                ui.label("Each game you win");
                ui.label("+5 VP");
                ui.end_row();
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Skill Tree staples (claim in any order)").strong());
            ui.label(RichText::new("Each one costs 2 VP more than the last: 5, 7, 9 … 21 (117 for all nine). Suggested order for value:").small());
            egui::Grid::new("staples").striped(true).show(ui, |ui| {
                for (k, s) in league::STAPLES.iter().enumerate() {
                    ui.label(format!("{}.", k + 1));
                    ui.label(*s);
                    ui.label(format!("{} VP", league::staple_cost(k as u32 + 1)));
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Shop (30 VP each, one purchase per session)").strong());
            let id = this.deck.identity(&this.db).unwrap_or(ColorSet(0b11111));
            for (colour, items) in league::SHOP {
                let relevant = match colour {
                    "Land" | "Colorless" => true,
                    c => ColorSet::parse(c).map(|s| s.is_subset_of(id)).unwrap_or(false),
                };
                ui.label(
                    RichText::new(format!("{}: {}", colour, items.join(", ")))
                        .small()
                        .color(if relevant { Color32::from_rgb(200, 230, 200) } else { Color32::from_gray(120) }),
                );
            }
        };
        if Self::narrow(ui) {
            ScrollArea::vertical().id_salt("trade_narrow").auto_shrink([false, false]).show(ui, |ui| {
                left(self, ui, acts);
                ui.add_space(12.0);
                right(self, ui);
            });
        } else {
            ui.columns(2, |cols| {
                let (a, b) = cols.split_at_mut(1);
                left(self, &mut a[0], acts);
                right(self, &mut b[0]);
            });
        }
    }

    // ------------------------------------------------------------------ upgrades

    fn upgrade_row(&mut self, ui: &mut Ui, u: &crate::upgrades::Upgrade, acts: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:+.1}", u.gain))
                    .strong()
                    .color(Color32::from_rgb(140, 210, 140)),
            )
            .on_hover_text(format!(
                "Scores {:.1} better than {}, your weakest card",
                u.gain, u.replaces
            ));
            let resp = ui.add(
                egui::Label::new(
                    RichText::new(&u.card.name)
                        .color(cards::lighten_for_text(cards::frame_color(&u.card))),
                )
                .sense(Sense::click()),
            );
            let resp = self.with_zoom(resp, &u.card, None);
            if resp.clicked() {
                acts.push(Action::Select(u.card.name.clone()));
            }
            cost_widget(ui, &u.card.mana_cost, 13.0);
            ui.label(RichText::new(&u.card.rarity).small().weak());
        });
        let detail = match &u.source {
            crate::upgrades::Source::Pool { cost, floor } => format!(
                "Claim for {} VP{} · replaces {}",
                cost,
                floor
                    .map(|f| format!(" (trade in {} that round)", f))
                    .unwrap_or_default(),
                u.replaces
            ),
            crate::upgrades::Source::Packs {
                set_name,
                packs,
                usable_from,
                you,
                table,
                league,
            } => format!(
                "{} · {}, usable from Session {}\nYou open it {:.0}% · your table {:.0}% · anyone in the league {:.0}%",
                set_name,
                if *packs == 0 {
                    "not in your packs - draft it from a table-mate".to_string()
                } else {
                    format!("{} of your packs", packs)
                },
                usable_from,
                you * 100.0,
                table * 100.0,
                league * 100.0
            ),
        };
        ui.label(RichText::new(detail).small());
        if !u.reasons.is_empty() {
            ui.label(
                RichText::new(
                    u.reasons
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" · "),
                )
                .small()
                .weak(),
            );
        }
        ui.add_space(6.0);
    }

    fn upgrades_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        page_title(ui, "Upgrades for this deck");
        if self.deck.commander.is_none() {
            ui.label("Choose a commander first (Commanders tab), then this shows the cards that would improve its deck and how to get them.");
            return;
        }
        home::help(
            ui,
            "Cards you don't own that would improve your deck.",
            "Cards that score better than your deck's weakest card: what's in the Public Pool to claim now, and what could come in the league packs still to be handed out, with the odds of opening it.",
        );
        let next = league::upcoming_session().number;
        if self.memo.upgrades.is_none() {
            self.memo.upgrades = Some(crate::upgrades::upgrades(
                &self.deck,
                &self.db,
                &self.coll,
                &self.rules,
                &self.public_pool,
                next,
            ));
        }
        let ups = self.memo.upgrades.clone().unwrap_or_default();
        let (pool, packs): (Vec<_>, Vec<_>) = ups
            .into_iter()
            .partition(|u| matches!(u.source, crate::upgrades::Source::Pool { .. }));
        // On a phone the two lists stack and the page scrolls as one, so each list takes only
        // the height it needs (a full-height list hid the second one).
        let narrow = Self::narrow(ui);
        let mut page = |this: &mut Self, ui: &mut Ui| columns_or_stack(ui, 2, |col, ui| match col {
            0 => {
                ui.label(RichText::new("Claim from the Public Pool now").strong().size(16.0));
                ui.label(
                    RichText::new(format!(
                        "Public Pool list: {} cards ({} different). Claims cost 2x the card's VP; rares and mythics need a rare/mythic traded in the same round.",
                        this.public_pool.total(),
                        this.public_pool.counts.len()
                    ))
                    .small(),
                );
                egui::CollapsingHeader::new("Update the Public Pool list")
                    .default_open(this.public_pool.counts.is_empty())
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Copy the Public Pool from Mana Mixer's trade page and paste it here (Ctrl+V), or drop the file on the box.")
                                .small(),
                        );
                        ScrollArea::vertical().id_salt("public_scroll").max_height(140.0).show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut this.public_text)
                                    .hint_text("1 Arbiter of Woe\n1 Incinerating Blast\n...")
                                    .desired_rows(5)
                                    .desired_width(f32::INFINITY)
                                    .font(egui::TextStyle::Monospace),
                            );
                        });
                        let n = league::parse_import(&this.public_text).len();
                        if ui.add_enabled(n > 0, egui::Button::new(format!("Save as the Public Pool ({} cards)", n))).clicked() {
                            match crate::upgrades::save_public_pool(&this.data_dir, &this.public_text) {
                                Ok(n) => {
                                    this.public_pool = crate::upgrades::load_public_pool(&this.data_dir);
                                    this.public_text.clear();
                                    this.memo.upgrades = None;
                                    this.status = format!("Saved {} different cards as the Public Pool.", n);
                                }
                                Err(e) => this.status = e,
                            }
                        }
                    });
                ui.add_space(6.0);
                ScrollArea::vertical().id_salt("pool_ups").auto_shrink([false, narrow]).show(ui, |ui| {
                    if pool.is_empty() {
                        ui.label(RichText::new(if this.public_pool.counts.is_empty() {
                            "No Public Pool list yet."
                        } else {
                            "Nothing in the pool beats your weakest card."
                        }).weak());
                    }
                    if let Some(top) = pool.first() {
                        let plan = crate::upgrades::trade_ins_for(top, &this.deck, &this.db, &this.coll, &this.rules);
                        let vp: u32 = plan.iter().map(|t| t.vp).sum();
                        ui.label(
                            RichText::new(format!(
                                "To claim {} this round, trade in: {} ({} VP)",
                                top.card.name,
                                plan.iter().map(|t| format!("{}x {}{}", t.copies, t.card.name, crate::league::deck_note(t))).collect::<Vec<_>>().join(", "),
                                vp
                            ))
                            .small()
                            .color(Color32::from_rgb(255, 205, 80)),
                        );
                        ui.add_space(6.0);
                    }
                    for u in pool.iter().take(25) {
                        this.upgrade_row(ui, u, acts);
                    }
                });
            }
            _ => {
                ui.label(RichText::new(format!("Could come in packs (Session {} on)", next)).strong().size(16.0));
                ui.label(
                    RichText::new(
                        "\"Your table\" = opened at your 4-player draft table, so it's in your face-up draft. \"League\" = opened by any of the 8 \
                         players, who might trade it into the pool. Who opens Marvel or Hobbit packs comes from Season & Rules > League starter \
                         packs; your table is you plus 3 of the other 7 (any seating equally likely). Odds use typical Play Booster rarity rates. \
                         Nauctis cards appear once it's released and added (Settings > Update card database).",
                    )
                    .small(),
                );
                ui.add_space(6.0);
                ScrollArea::vertical().id_salt("pack_ups").auto_shrink([false, narrow]).show(ui, |ui| {
                    if packs.is_empty() {
                        ui.label(RichText::new("Nothing found.").weak());
                    }
                    for u in packs.iter().take(40) {
                        this.upgrade_row(ui, u, acts);
                    }
                });
            }
        });
        if narrow {
            ScrollArea::vertical()
                .id_salt("upgrades_narrow")
                .auto_shrink([false, false])
                .show(ui, |ui| page(self, ui));
        } else {
            page(self, ui);
        }
    }

    // ------------------------------------------------------------------ stats

    fn stats_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let st = analysis::stats(&self.deck, &self.db);
        let plan = analysis::deck_plan(&self.deck, &self.db, &self.rules);
        let targets = plan.curve;
        page_title(ui, "Stats & mana");
        ScrollArea::vertical()
            .id_salt("stats_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Notes wrap at the screen edge (on a phone a long line was cut off).
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                columns_or_stack(ui, 3, |col, ui| match col {
                    // Mana curve chart.
                    0 => {
                        ui.label(RichText::new("Mana curve (non-land)").strong());
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 180.0), Sense::hover());
                        let max = st
                            .curve
                            .iter()
                            .chain(targets.iter())
                            .copied()
                            .max()
                            .unwrap_or(1)
                            .max(1) as f32;
                        let bw = rect.width() / 6.0;
                        for b in 0..6 {
                            let x = rect.left() + b as f32 * bw;
                            let h = (rect.height() - 34.0) * st.curve[b] as f32 / max;
                            let bar = egui::Rect::from_min_max(
                                pos2(x + 8.0, rect.bottom() - 18.0 - h),
                                pos2(x + bw - 8.0, rect.bottom() - 18.0),
                            );
                            ui.painter().rect_filled(
                                bar,
                                CornerRadius::from(3.0),
                                Color32::from_rgb(90, 150, 230),
                            );
                            let ty =
                                rect.bottom() - 18.0 - (rect.height() - 34.0) * targets[b] as f32 / max;
                            ui.painter().line_segment(
                                [pos2(x + 4.0, ty), pos2(x + bw - 4.0, ty)],
                                Stroke::new(2.0, Color32::from_rgb(255, 205, 80)),
                            );
                            ui.painter().text(
                                pos2(x + bw / 2.0, bar.top() - 2.0),
                                egui::Align2::CENTER_BOTTOM,
                                st.curve[b].to_string(),
                                FontId::proportional(13.0),
                                Color32::WHITE,
                            );
                            ui.painter().text(
                                pos2(x + bw / 2.0, rect.bottom()),
                                egui::Align2::CENTER_BOTTOM,
                                curve_label(b),
                                FontId::proportional(12.0),
                                Color32::GRAY,
                            );
                    }
                    ui.label(
                        RichText::new(format!(
                            "Average mana value {:.2} · yellow lines = target for a {} deck",
                            st.avg_mv,
                            plan.archetype.label()
                        ))
                        .small(),
                    )
                    .on_hover_text(format!(
                        "Read from your commander: {}. Aim for {}-{} creatures, about {:.0} removal and {:.0} card draw.",
                        plan.signals.join(", "),
                        plan.creatures.0,
                        plan.creatures.1,
                        plan.removal,
                        plan.draw
                    ));
                    if let Some(best) = crate::archetypes::best_for_deck(&self.deck, &self.db) {
                        ui.label(
                            RichText::new(format!(
                                "Plays most like: {} ({:.0}%)",
                                best.arch.name,
                                best.closeness * 100.0
                            ))
                            .small(),
                        )
                        .on_hover_text(format!(
                            "{}\n{} fitting cards: {}",
                            best.arch.plan,
                            best.cards.len(),
                            best.cards
                                .iter()
                                .take(12)
                                .map(|(c, _)| c.name.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new("Card types").strong());
                    for (t, n) in &st.types {
                        ui.label(format!("{}: {}", t, n));
                    }
                    }

                    // Colours.
                    1 => {
                        ui.label(RichText::new("Colour needs vs. mana sources").strong());
                        let id = self.deck.identity(&self.db).unwrap_or_default();
                        for i in 0..5 {
                            if st.pips[i] == 0 && !id.contains(i) {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                let (fill, _) = cards::symbol_colors(&COLORS[i].to_string());
                                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 7.0, fill);
                                ui.painter().circle_stroke(
                                    r.center(),
                                    7.0,
                                    Stroke::new(1.0, Color32::from_gray(150)),
                                );
                                ui.label(format!(
                                    "{}: {} pips · {} sources",
                                    analysis::color_name(i),
                                    st.pips[i],
                                    st.sources[i]
                                ));
                            });
                    }
                    let (lo, hi) = analysis::land_range(&self.rules);
                    // The same land count the auto-build uses: the commander's archetype target
                    // when it has one (it was playtested), else the curve-based advice.
                    let arch = self
                        .deck
                        .commander
                        .as_ref()
                        .and_then(|c| crate::archetypes::for_commander(c));
                    let (rec, why) = match arch.and_then(|a| crate::archetypes::targets(a).lands) {
                        Some(n) => (
                            n.clamp(lo, hi).min(analysis::land_cap(&self.rules)),
                            " for this archetype",
                        ),
                        None => (analysis::recommended_lands(st.avg_mv, &self.rules), ""),
                    };
                    ui.label(format!(
                        "Lands: {} · recommended {}{} (usual range {}-{})",
                        st.lands, rec, why, lo, hi
                    ));
                    // Castability: how often each spell can be cast on curve with this mana base.
                    let cast = crate::mana::castability(&self.deck, &self.db);
                    let le = crate::mana::land_equivalents(&self.deck, &self.db);
                    let cap = analysis::land_cap(&self.rules);
                    ui.label(
                        RichText::new(format!(
                            "Castable on curve: {:.0}% on average · land-equivalents {} (auto-build stops at {})",
                            cast.mean * 100.0,
                            le,
                            cap
                        ))
                        .color(if le > hi || le < lo {
                            Color32::from_rgb(255, 150, 110)
                        } else {
                            Color32::from_rgb(150, 220, 150)
                        }),
                    )
                    .on_hover_text(
                        "The chance of having enough lands and the right colours to cast each spell on the turn its mana value says. Land-equivalents count lands and landcycling cards. Auto-build stops at its own limit (the middle of the usual range); it is a building rule of thumb, not a league rule.",
                    );
                    let hard: Vec<String> = cast
                        .cards
                        .iter()
                        .take(4)
                        .map(|(n, p)| format!("{} {:.0}%", n, p * 100.0))
                        .collect();
                    ui.label(RichText::new(format!("Hardest to cast: {}", hard.join(" · "))).small());
                    if small_btn(ui, "Re-pick basics for castability")
                        .on_hover_text("Keeps the same number of basic lands but chooses them so your spells are castable on curve as often as possible. Undo goes back.")
                        .clicked()
                    {
                        let mut d = self.deck.clone();
                        let (before, after) = crate::mana::rebalance_basics(&mut d, &self.db);
                        acts.push(Action::ApplyDeck(
                            d,
                            format!("Basics re-picked: castable on curve {:.1}% -> {:.1}%.", before * 100.0, after * 100.0),
                        ));
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new("What the deck does").strong());
                    for r in Role::ALL {
                        if let Some(n) = st.roles.get(&r) {
                            ui.label(format!("{}: {}", r.label(), n));
                        }
                    }
                    let removal = *st.roles.get(&Role::Removal).unwrap_or(&0);
                    if removal < 5 {
                        ui.colored_label(
                            Color32::from_rgb(255, 190, 110),
                            format!("Only {} removal - aim for 5+.", removal),
                        );
                    }
                    if st.creatures < 14 && st.nonlands > 20 {
                        ui.colored_label(
                            Color32::from_rgb(255, 190, 110),
                            format!("{} creatures is low - aim for 15+.", st.creatures),
                        );
                    }
                    }

                    // Weakest cards.
                    _ => {
                        ui.label(RichText::new("Weakest cards (cut candidates)").strong());
                        let weakest = self
                            .memo
                            .weakest
                            .get_or_insert_with(|| {
                                analysis::weakest(&self.deck, &self.db, &self.rules)
                                    .iter()
                                    .take(10)
                                    .map(|s| (s.card.name.clone(), s.score))
                                    .collect()
                            })
                            .clone();
                        for (name, score) in weakest {
                            ui.horizontal(|ui| {
                                ui.label(format!("{:.1}", score));
                                if ui.link(&name).clicked() {
                                    acts.push(Action::Select(name.clone()));
                                    self.tab = Tab::Build;
                                }
                            });
                    }
                    // What each card is for: jobs tallied, and cards with none (filler).
                    ui.add_space(8.0);
                    ui.label(RichText::new("Card jobs").strong()).on_hover_text(
                        "What each spell does for the deck: locks, removal, sweepers, card advantage, ramp, flyers, deathtouch/lifelink, drain. A card with no job is filler.",
                    );
                    let mut tally: std::collections::BTreeMap<&'static str, u32> = Default::default();
                    let mut filler: Vec<String> = Vec::new();
                    for (card, n) in analysis::resolved(&self.deck, &self.db) {
                        if card.is_land() {
                            continue;
                        }
                        let jobs = crate::cohesion::jobs(card);
                        if jobs.is_empty() {
                            filler.push(card.name.clone());
                        }
                        for j in jobs {
                            *tally.entry(j.label()).or_default() += n;
                        }
                    }
                    for (job, n) in &tally {
                        ui.label(format!("{}: {}", job, n));
                    }
                    if filler.is_empty() {
                        ui.label(RichText::new("No filler: every spell has a job.").color(Color32::from_rgb(150, 220, 150)));
                    } else {
                        ui.label(RichText::new(format!("Filler ({}): no clear role", filler.len())).color(Color32::from_rgb(255, 190, 110)));
                        for name in filler {
                            if ui.link(&name).clicked() {
                                acts.push(Action::Select(name.clone()));
                                self.tab = Tab::Build;
                            }
                        }
                    }
                    if !self.rules.keep.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Always kept").strong()).on_hover_text(
                            "Cards you locked in (right-click a card > Always keep this card). Click one to stop keeping it.",
                        );
                        for name in self.rules.keep.clone() {
                            if ui.link(format!("{} (stop keeping)", name)).clicked() {
                                acts.push(Action::Keep(name, false));
                            }
                        }
                    }
                    if !self.rules.avoid.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Never used").strong()).on_hover_text(
                            "Cards you ruled out (right-click a card > Never use this card). Click one to allow it again.",
                        );
                        for name in self.rules.avoid.clone() {
                            if ui.link(format!("{} (allow again)", name)).clicked() {
                                acts.push(Action::Avoid(name, false));
                            }
                        }
                    }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Simulate 20,000 opening hands").clicked() {
                        acts.push(Action::Simulate);
                    }
                    if ui.button("Draw a sample hand").clicked() {
                        acts.push(Action::NewHand);
                    }
                    if !self.hand.is_empty() && ui.button("Draw a card").clicked() {
                        acts.push(Action::Draw);
                    }
                });
                if let Some(r) = &self.sim {
                    columns_or_stack(ui, 2, |col, ui| match col {
                        0 => {
                            ui.label(RichText::new("Lands in opening hand").strong());
                            for (k, n) in r.land_hist.iter().enumerate() {
                                let p = *n as f32 / r.trials as f32;
                                if *n > 0 {
                                    ui.horizontal(|ui| {
                                        ui.label(format!("{} lands", k));
                                        ui.add(
                                            egui::ProgressBar::new(p)
                                                .desired_width(220.0)
                                                .text(format!("{:.0}%", p * 100.0)),
                                        );
                                    });
                                }
                        }
                        ui.label(
                            RichText::new(format!(
                                "Keepable (2-5 lands): {:.0}%",
                                r.keepable * 100.0
                            ))
                            .strong(),
                        );
                        }
                        _ => {
                            ui.label(RichText::new("Hitting land drops (on the play)").strong());
                            for k in 0..6 {
                                ui.label(format!(
                                    "{} lands by turn {}: {:.0}%",
                                    k + 1,
                                    k + 1,
                                    r.land_drops[k] * 100.0
                                ));
                        }
                        if let Some((mv, p)) = r.commander_on_curve {
                            ui.label(
                                RichText::new(format!(
                                    "Commander castable on turn {}: {:.0}%",
                                    mv,
                                    p * 100.0
                                ))
                                .strong(),
                            );
                        }
                        }
                    });
                }
                if !self.hand.is_empty() {
                    let lands = self
                        .hand
                        .iter()
                        .filter(|n| self.db.get(n).is_some_and(|c| c.is_land()))
                        .count();
                    ui.label(
                        RichText::new(format!(
                            "Sample hand: {} cards, {} lands",
                            self.hand.len(),
                            lands
                        ))
                        .strong(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for n in self.hand.clone() {
                            if let Some(c) = self.db.get(&n).cloned() {
                                let resp = self.show_card(
                                    ui,
                                    CardLook {
                                        card: &c,
                                        width: 140.0,
                                        image: None,
                                        badge: None,
                                        dimmed: false,
                                        selected: false,
                                    },
                                );
                                if resp.clicked() {
                                    acts.push(Action::Select(c.name.clone()));
                                }
                            }
                        }
                    });
                }
            });
    }

    // ------------------------------------------------------------------ season

    fn season_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        ScrollArea::vertical()
            .id_salt("season_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| self.season_body(ui, acts));
    }

    fn season_body(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        self.table_section(ui);
        ui.add_space(6.0);
        page_title(ui, "Season 2 schedule & rules");
        let next = league::upcoming_session().number;
        wide_table(ui, "schedule_x", |ui| {
            egui::Grid::new("schedule")
                .striped(true)
                .spacing(vec2(16.0, 6.0))
                .show(ui, |ui| {
                    for h in ["#", "Date", "Deck", "What happens", ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for s in &league::SESSIONS {
                        let (size, single) = s.deck_rules();
                        let using = s.number == self.rules.session;
                        let mark = |t: String| {
                            if using {
                                RichText::new(t)
                                    .strong()
                                    .color(Color32::from_rgb(255, 205, 80))
                            } else {
                                RichText::new(t)
                            }
                        };
                        ui.label(mark(s.number.to_string()));
                        ui.label(mark(s.date_label()));
                        ui.label(mark(format!(
                            "{} cards{}",
                            size,
                            if single { ", singleton" } else { "" }
                        )));
                        ui.label(mark(format!(
                            "{}{}",
                            s.label,
                            if s.number == next { "  (next)" } else { "" }
                        )));
                        if using {
                            ui.label(RichText::new("rules in use").small());
                        } else if small_btn(ui, "Build for this").clicked() {
                            acts.push(Action::Session(s.number));
                        }
                        ui.end_row();
                    }
                });
        });
        ui.add_space(10.0);
        ui.label(RichText::new("Rules (all season)").strong().size(16.0));
        ui.label("• Commander(s) count toward the deck size. • Cards only from your league pool. • Basic lands are free. • Colour identity applies.");
        ui.label("• The Prismatic Piper may partner with a mono-colour commander to add one colour (never a 3rd).");
        ui.label(format!(
            "• Land advice: {}-{} lands at this deck size.",
            analysis::land_range(&self.rules).0,
            analysis::land_range(&self.rules).1
        ));
        ui.add_space(6.0);
        egui::CollapsingHeader::new(RichText::new("League starter packs (who opens Marvel / Hobbit)").strong())
            .default_open(false)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(
                        "Used for pack odds on the Upgrades tab (Hobbit cards opened at your table can be drafted) \
                         and for the simulated opponents in commander playtests.",
                    )
                    .small(),
                );
                let mut changed = false;
                let roster = &mut self.rules.roster;
                wide_table(ui, "roster_x", |ui| {
                    egui::Grid::new("roster").striped(true).spacing(vec2(12.0, 4.0)).show(ui, |ui| {
                        for h in ["Player", "Kickoff Marvel", "Kickoff Hobbit", "Drafted packs (Sessions 2-4)"] {
                            ui.label(RichText::new(h).small().strong());
                        }
                        ui.end_row();
                        for (i, p) in std::iter::once(&mut roster.me).chain(roster.others.iter_mut()).enumerate() {
                            changed |= ui
                                .add_sized(
                                    [140.0, 20.0],
                                    egui::TextEdit::singleline(&mut p.name).interactive(i > 0),
                                )
                                .changed();
                            if ui.add(egui::DragValue::new(&mut p.kickoff_marvel).range(0..=9)).changed() {
                                p.kickoff_hobbit = 9 - p.kickoff_marvel;
                                changed = true;
                            }
                            ui.label(p.kickoff_hobbit.to_string());
                            ui.horizontal(|ui| {
                                changed |= ui.selectable_value(&mut p.weekly, "MSH".to_string(), "Marvel").changed();
                                changed |= ui.selectable_value(&mut p.weekly, "HOB".to_string(), "Hobbit").changed();
                            });
                            ui.end_row();
                        }
                    });
                });
                if small_btn(ui, "Reset to the Season 2 starting mix").clicked() {
                    *roster = crate::packs::Roster::default();
                    changed = true;
                }
                if changed {
                    let _ = self.rules.save(&self.data_dir.join("rules.json"));
                    self.rev += 1;
                }
            });
        self.opponents_section(ui);
        ui.collapsing("Advanced: change rules by hand", |ui| {
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label("Deck size");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.rules.deck_size).range(40..=100))
                    .changed();
            });
            ui.horizontal(|ui| {
                ui.label("Players per game");
                changed |= ui
                    .add(egui::DragValue::new(&mut self.rules.players).range(2..=6))
                    .changed();
                ui.label(
                    RichText::new(
                        "(3+ values board wipes, card draw and \"each opponent\" effects more)",
                    )
                    .small()
                    .weak(),
                );
            });
            changed |= ui
                .checkbox(
                    &mut self.rules.singleton,
                    "Singleton (one of each card except basics)",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.rules.commander_counts_toward_size,
                    "Commander counts toward deck size",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.rules.enforce_color_identity,
                    "Enforce colour identity",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.rules.enforce_collection,
                    "Only cards from my pool",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.rules.piper_free,
                    "The Prismatic Piper doesn't need to be in my pool",
                )
                .changed();
            if changed {
                acts.push(Action::RulesChanged);
            }
        });
        let dupes = league::singleton_conflicts(&self.deck, &self.db);
        if !dupes.is_empty() {
            ui.add_space(8.0);
            ui.label(
                RichText::new("Before singleton (Session 6), cut these extra copies:").strong(),
            );
            for (n, c) in dupes {
                ui.label(format!("{} x {}", c, n));
            }
        }
    }

    // ------------------------------------------------------------------ collection

    fn collection_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        page_title(ui, "My league pool");
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} cards ({} different).",
                self.coll.total(),
                self.coll.counts.len()
            ));
            if ui.button("Copy pool for Mana Mixer").clicked() {
                acts.push(Action::Copy(
                    league::export_pool(&self.db, &self.coll),
                    "your pool list",
                ));
            }
        });
        if Self::narrow(ui) {
            // Phone: the add/import tools fold away so the pool list gets the screen.
            egui::CollapsingHeader::new(RichText::new("Add cards or import a list").strong())
                .id_salt("coll_tools")
                .show(ui, |ui| self.collection_tools(ui, acts));
            ui.separator();
            self.collection_list(ui, acts);
        } else {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(380.0);
                    self.collection_tools(ui, acts);
                });
                ui.separator();
                self.collection_list(ui, acts);
            });
        }
    }

    /// My pool: adding cards one at a time, and importing or removing a whole list.
    fn collection_tools(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        ui.label(RichText::new("Add cards you opened or traded for").strong());
        let mut q = std::mem::take(&mut self.coll_query);
        if let Some(n) = self.name_search(ui, "coll_q", &mut q, true) {
            acts.push(Action::Own(n, 1));
        }
        self.coll_query = q;
        ui.add_space(14.0);
        ui.separator();
        ui.label(RichText::new("Import from Mana Mixer, or remove a list").strong());
        ui.label(
            RichText::new(
                "Drag your Mana Mixer (or ManaBox) export file onto this window, or paste it below with Ctrl+V - lines like \"1 Red Hulk (MSH) 149\" or a CSV with Name and Quantity columns.",
            )
            .small(),
        );
        // Buttons above the box, so a long list can't push them off the screen.
        let parsed = league::parse_import(&self.import_text);
        let total: u32 = parsed.iter().map(|l| l.count).sum();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!parsed.is_empty(), egui::Button::new("Add to my pool"))
                .on_hover_text("Adds these cards to what you already have")
                .clicked()
            {
                acts.push(Action::Import(self.import_text.clone(), false));
            }
            if ui
                .add_enabled(!parsed.is_empty(), egui::Button::new("Replace my pool"))
                .on_hover_text("Your pool becomes exactly this list (the old one is saved as data/collection.backup.txt)")
                .clicked()
            {
                acts.push(Action::Import(self.import_text.clone(), true));
            }
            if ui
                .add_enabled(!parsed.is_empty(), egui::Button::new("Remove from my pool"))
                .on_hover_text("Takes these cards out of your pool - e.g. the cards you traded in")
                .clicked()
            {
                acts.push(Action::RemoveList(self.import_text.clone()));
            }
            if ui
                .add_enabled(!self.import_text.is_empty(), egui::Button::new("Clear"))
                .clicked()
            {
                self.import_text.clear();
            }
        });
        if !parsed.is_empty() {
            ui.label(
                RichText::new(format!("{} cards ({} different) ready to import.", total, parsed.len()))
                    .small()
                    .color(Color32::from_rgb(150, 220, 150)),
            );
        }
        ScrollArea::vertical()
            .id_salt("import_scroll")
            .max_height(320.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.import_text)
                        .hint_text("1 Red Hulk (MSH) 149\n2 Web Up (MSH) 41\n...")
                        .desired_rows(8)
                        .desired_width(ui.available_width().min(370.0))
                        .font(egui::TextStyle::Monospace),
                );
            });
    }

    /// One card of the pool on a phone: the mana cost and trade value keep their place at the
    /// right edge, and a long name is cut short instead of pushing them off the screen.
    fn pool_row(&mut self, ui: &mut Ui, name: &str, n: u32, acts: &mut Vec<Action>) {
        let card = self.db.get(name).cloned();
        let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            if step_button(ui, " - ").clicked() {
                acts.push(Action::Own(name.to_string(), -1));
            }
            ui.label(RichText::new(n.to_string()).monospace());
            if step_button(ui, " + ").clicked() {
                acts.push(Action::Own(name.to_string(), 1));
            }
            let Some(c) = card else {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{} (not in card database)", name)).color(Color32::YELLOW),
                    )
                    .truncate(),
                );
                return;
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{} VP", league::vp_value(&c))).small())
                    .on_hover_text(format!("{} · trades in for {} VP", c.rarity, league::vp_value(&c)));
                cost_widget(ui, &c.mana_cost, 14.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let text = RichText::new(name).color(cards::lighten_for_text(cards::frame_color(&c)));
                    let resp = ui.add(egui::Label::new(text).truncate().sense(Sense::click()));
                    let resp = self.with_zoom(resp, &c, None);
                    if resp.clicked() {
                        acts.push(Action::Select(name.to_string()));
                    }
                });
            });
        });
    }

    /// My pool: every card owned, with - and + to change the count.
    fn collection_list(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let mut rows: Vec<(String, u32)> = self
            .coll
            .counts
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        ScrollArea::vertical()
            .id_salt("coll_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if Self::narrow(ui) {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (name, n) in &rows {
                        self.pool_row(ui, name, *n, acts);
                    }
                    return;
                }
                egui::Grid::new("coll").striped(true).min_col_width(0.0).show(ui, |ui| {
                    for (name, n) in rows {
                        let card = self.db.get(&name).cloned();
                        if step_button(ui, " - ").on_hover_text(format!("Remove one {}", name)).clicked() {
                            acts.push(Action::Own(name.clone(), -1));
                        }
                        ui.label(RichText::new(n.to_string()).monospace())
                            .on_hover_text(format!("You own {}", n));
                        if step_button(ui, " + ").on_hover_text(format!("Add one {}", name)).clicked() {
                            acts.push(Action::Own(name.clone(), 1));
                        }
                        match &card {
                            Some(c) => {
                                let resp =
                                    ui.add(
                                        egui::Label::new(RichText::new(&name).color(
                                            cards::lighten_for_text(cards::frame_color(c)),
                                        ))
                                        .sense(Sense::click()),
                                    );
                                let resp = self.with_zoom(resp, c, None);
                                if resp.clicked() {
                                    acts.push(Action::Select(name.clone()));
                                }
                                cost_widget(ui, &c.mana_cost, 14.0);
                                // One letter keeps the row inside the panel; the full
                                // rarity and trade value are on hover.
                                let short: String = c.rarity.chars().take(1).collect::<String>().to_uppercase();
                                ui.label(RichText::new(format!("{} · {} VP", short, league::vp_value(c))).small())
                                    .on_hover_text(format!("{} · trades in for {} VP", c.rarity, league::vp_value(c)));
                            }
                            None => {
                                ui.colored_label(
                                    Color32::YELLOW,
                                    format!("{} (not in card database)", name),
                                );
                                ui.label("");
                                ui.label("");
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    }
                });
            });
    }
}

impl GuiApp {
    /// A card list dragged onto the window goes into the My Pool import box, ready to check
    /// and import; while a file hovers over the window, a hint says where it will go.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let (hovering, dropped) =
            ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        if hovering {
            let screen = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop_hint"),
            ));
            painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(190));
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                "Drop your Mana Mixer file to import your pool",
                FontId::proportional(28.0),
                Color32::WHITE,
            );
        }
        if dropped.is_empty() {
            return;
        }
        let mut text = String::new();
        let mut names = Vec::new();
        for f in &dropped {
            let label = f
                .path()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| f.path().display().to_string());
            match dropped_bytes(f.as_ref()) {
                Ok(b) => {
                    text += &league::decode_text(&b);
                    text.push('\n');
                    names.push(label);
                }
                Err(e) => self.status = format!("Couldn't read {}: {}", label, e),
            }
        }
        let parsed = league::parse_import(&text);
        if parsed.is_empty() {
            if !names.is_empty() {
                self.status = format!("No card list found in {}.", names.join(", "));
            }
            return;
        }
        let total: u32 = parsed.iter().map(|l| l.count).sum();
        self.import_text = text;
        self.tab = Tab::Collection;
        self.status = format!(
            "Loaded {} cards from {} - press \"Add to my pool\" or \"Replace my pool\" to import them.",
            total,
            names.join(", ")
        );
    }
}

/// The browser runs on a device with a touch screen.
#[cfg(target_arch = "wasm32")]
fn touch_screen() -> bool {
    web_sys::window().is_some_and(|w| w.navigator().max_touch_points() > 0)
}

impl eframe::App for GuiApp {
    /// egui lets a finger scroll only once it has seen a touch, so the first swipe after the
    /// page loaded did nothing. One touch that never happened (cancelled) tells it at once.
    #[cfg(target_arch = "wasm32")]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !std::mem::replace(&mut self.touch_told, true) && touch_screen() {
            raw.events.push(egui::Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(0),
                phase: egui::TouchPhase::Cancel,
                pos: pos2(0.0, 0.0),
                force: None,
            });
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let frame_start = web_time::Instant::now();
        // Phone-width screens get finger-sized controls: buttons, checkboxes and menus at
        // least 36 px tall with 8 px between rows (about 44 px per tap target, the usual
        // touch guideline); the desktop keeps its compact sizes.
        let narrow = ctx.content_rect().width() < NARROW_WIDTH;
        // Hints wrap inside a phone's screen instead of running off its edge, also at a large
        // text size. (Read here: asking `ctx` inside `global_style_mut` hangs.)
        let hint = (ctx.content_rect().width() - 28.0).clamp(160.0, 320.0) as u32;
        if self.touch_style != Some((narrow, hint)) {
            self.touch_style = Some((narrow, hint));
            ctx.global_style_mut(|s| {
                // On a phone a swipe that starts on text scrolls instead of selecting it.
                s.interaction.selectable_labels = !narrow;
                if narrow {
                    s.spacing.button_padding = vec2(12.0, 9.0);
                    s.spacing.interact_size.y = 36.0;
                    s.spacing.item_spacing = vec2(8.0, 8.0);
                    s.spacing.icon_width = 20.0;
                    s.spacing.icon_width_inner = 12.0;
                    s.spacing.tooltip_width = hint as f32;
                } else {
                    let d = egui::style::Spacing::default();
                    s.spacing.button_padding = vec2(10.0, 5.0);
                    s.spacing.interact_size.y = d.interact_size.y;
                    s.spacing.item_spacing = vec2(8.0, 6.0);
                    s.spacing.icon_width = d.icon_width;
                    s.spacing.icon_width_inner = d.icon_width_inner;
                    s.spacing.tooltip_width = d.tooltip_width;
                }
            });
            ctx.request_repaint();
        }
        self.images.poll(&ctx);
        self.poll_jobs(&ctx);
        self.handle_dropped_files(&ctx);
        self.play_autoplay();
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        {
            let lost = crate::vfs::take_not_kept();
            if !lost.is_empty() {
                let names: Vec<&str> =
                    lost.iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect();
                self.status = format!(
                    "Not saved in this browser (storage full or file too big): {}. It stays until you close the page.",
                    names.join(", ")
                );
            }
        }
        // Ctrl + / Ctrl - zoom: remember the size the user picked.
        let zoom = ctx.zoom_factor();
        if (zoom - self.zoom_set).abs() > 0.01 && !ctx.input(|i| i.pointer.any_down()) {
            self.settings.text_scale = zoom;
            self.zoom_set = zoom;
            self.save_settings();
        }
        let on_table = self.tab == Tab::Play && self.play.on_table() && self.play.in_game();
        let want = if on_table {
            table_zoom(self.settings.text_scale, ctx.content_rect().width() * zoom)
        } else {
            self.settings.text_scale
        };
        if (want - self.zoom_set).abs() > 0.001 {
            self.zoom_set = want;
            ctx.set_zoom_factor(want);
        }
        if self.memo.rev != self.rev {
            self.memo = Memo {
                rev: self.rev,
                ..Default::default()
            };
        }
        if self.sort == SortBy::Score && self.memo.scores.is_none() {
            let scores = self
                .db
                .cards
                .iter()
                .map(|c| {
                    (
                        c.name.clone(),
                        analysis::score_card(c, &self.deck, &self.db, &self.rules).0,
                    )
                })
                .collect();
            self.memo.scores = Some(scores);
        }
        let mut acts: Vec<Action> = Vec::new();
        if self.tab == Tab::Night {
            self.night_sync();
        }
        Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            self.top_bar(ui, &mut acts);
            ui.add_space(2.0);
        });
        // A phone's card table shows new messages over the table instead (`table_toast`).
        // (`night_game` shows its own line too.)
        let table =
            narrow && (on_table || self.tab == Tab::Night && self.night.game.playing());
        if !table {
        Panel::bottom("status").show(ui, |ui| {
            if narrow {
                // Phone: the message gets the whole width, up to two lines (image counts are
                // in Settings).
                let mut job = egui::text::LayoutJob::simple(
                    self.status.clone(),
                    egui::TextStyle::Body.resolve(ui.style()),
                    Color32::from_rgb(200, 220, 255),
                    ui.available_width(),
                );
                job.wrap.max_rows = 2;
                ui.add(egui::Label::new(job)).on_hover_text(&self.status);
                return;
            }
            // Right-hand details first, so the status message gets the rest of the row and is
            // cut short (full text on hover) instead of running underneath them.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let files = if cfg!(target_arch = "wasm32") {
                    "Your pool, decks and settings are kept in this browser.".to_string()
                } else {
                    format!("Your files are kept in {}", self.data_dir.display())
                };
                ui.label(RichText::new("Files").small().weak()).on_hover_text(files);
                if self.settings.real_images {
                    let pending = self.images.pending();
                    let text = if pending > 0 {
                        format!(
                            "Card images: {} saved, {} downloading · ",
                            self.images.loaded(),
                            pending
                        )
                    } else if self.images.failures() > 0 && self.images.loaded() == 0 {
                        "Card images offline - showing drawn cards · ".to_string()
                    } else {
                        format!("Card images: {} saved · ", self.images.loaded())
                    };
                    ui.label(RichText::new(text).small().weak());
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.status).color(Color32::from_rgb(200, 220, 255)),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&self.status);
                });
            });
        });
        }
        // Activity bar: every background job in one place, with progress, Stop, and a click
        // through to its page. Hidden when nothing is running.
        let mut jobs: Vec<(String, f32, Tab, Option<Action>, bool)> = Vec::new();
        if let Some(j) = &self.lab_job {
            jobs.push((
                format!("Playtest lab: {}", j.stage()),
                j.fraction(),
                Tab::Lab,
                Some(Action::StopLab),
                false,
            ));
        }
        if let Some(j) = &self.measure_job {
            let f = (j.done.load(std::sync::atomic::Ordering::Relaxed) as f32
                / j.total.max(1) as f32)
                .min(1.0);
            jobs.push((
                "Measuring card power".into(),
                f,
                Tab::Lab,
                Some(Action::StopMeasure),
                false,
            ));
        }
        if let Some(j) = &self.extra.syn_job {
            jobs.push((
                "Card synergy test".into(),
                j.fraction(),
                Tab::Lab,
                Some(Action::StopSynergy),
                false,
            ));
        }
        if let Some(j) = &self.opt.job {
            jobs.push((j.label(), j.fraction(), Tab::Lab, None, true));
        }
        if let Some(j) = &self.rank_job {
            let f = (j.done.load(std::sync::atomic::Ordering::Relaxed) as f32
                / j.total.max(1) as f32)
                .min(1.0);
            jobs.push((
                "Ranking your commanders".into(),
                f,
                Tab::Commanders,
                None,
                false,
            ));
        }
        if self.data_job.is_some() {
            jobs.push(("Updating card data".into(), -1.0, self.tab, None, false));
        }
        if !jobs.is_empty() {
            Panel::bottom("activity").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Working")
                            .strong()
                            .color(Color32::from_rgb(255, 205, 80)),
                    );
                    for (label, f, tab, stop, is_opt) in jobs {
                        ui.separator();
                        if ui
                            .link(label.as_str())
                            .on_hover_text("Go to its page")
                            .clicked()
                        {
                            self.tab = tab;
                        }
                        if f > 0.0 {
                            ui.add(
                                egui::ProgressBar::new(f)
                                    .desired_width(120.0)
                                    .text(format!("{:.0}%", f * 100.0)),
                            );
                        } else if f == 0.0 {
                            // Started, nothing finished yet: a moving bar, not a stuck 0%.
                            ui.add(
                                egui::ProgressBar::new(0.0)
                                    .desired_width(120.0)
                                    .animate(true)
                                    .text("starting"),
                            );
                        } else {
                            ui.spinner();
                        }
                        if let Some(a) = stop {
                            if small_btn(ui, "Stop").clicked() {
                                acts.push(a);
                            }
                        } else if is_opt && small_btn(ui, "Stop").clicked() {
                            if let Some(j) = &self.opt.job {
                                j.cancel();
                            }
                        }
                    }
                });
            });
        }
        if let Some(e) = &self.error {
            egui::CentralPanel::default().show(ui, |ui| {
                page_title(ui, "Something went wrong loading your files");
                ui.label(e.as_str());
            });
            return;
        }
        match self.tab {
            Tab::Home => {
                // Home lays itself out in one column when narrow (no sideways scroll).
                egui::CentralPanel::default().show(ui, |ui| self.home_tab(ui, &mut acts));
            }
            Tab::Build => self.build_tab(ui, &mut acts),
            Tab::Lab => {
                self.side_inspector(ui, &mut acts, "inspector_l");
                self.central(ui, "lab_tab", |this, ui| this.lab_tab(ui, &mut acts));
            }
            Tab::Commanders => {
                self.side_inspector(ui, &mut acts, "inspector_c");
                self.central(ui, "commanders_tab", |this, ui| this.commanders_tab(ui, &mut acts));
            }
            Tab::Draft => {
                self.side_inspector(ui, &mut acts, "inspector_d");
                self.central(ui, "draft_tab", |this, ui| this.draft_tab(ui, &mut acts));
            }
            Tab::Trade => {
                self.side_inspector(ui, &mut acts, "inspector_t");
                // One column when narrow (no sideways scroll).
                egui::CentralPanel::default().show(ui, |ui| self.trade_tab(ui, &mut acts));
            }
            Tab::Upgrades => {
                self.side_inspector(ui, &mut acts, "inspector_u");
                self.central(ui, "upgrades_tab", |this, ui| this.upgrades_tab(ui, &mut acts));
            }
            Tab::Stats => {
                self.central(ui, "stats_tab", |this, ui| this.stats_tab(ui, &mut acts));
            }
            Tab::Night => {
                egui::CentralPanel::default().show(ui, |ui| self.night_tab(ui));
            }
            Tab::Season => {
                self.central(ui, "season_tab", |this, ui| this.season_tab(ui, &mut acts));
            }
            Tab::Play => self.play_tab(ui),
            Tab::Archetypes => {
                self.side_inspector(ui, &mut acts, "inspector_a");
                self.central(ui, "archetypes_tab", |this, ui| this.archetypes_tab(ui, &mut acts));
            }
            Tab::Collection => {
                self.side_inspector(ui, &mut acts, "inspector_p");
                self.central(ui, "collection_tab", |this, ui| this.collection_tab(ui, &mut acts));
            }
        }
        if !acts.is_empty() {
            self.apply(acts, &ctx);
        }
        if std::env::var_os("MSH_PERF").is_some() {
            eprintln!(
                "frame {:.2} ms",
                frame_start.elapsed().as_secs_f64() * 1000.0
            );
        }
        let _ = Vec2::ZERO;
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_lab();
        self.autosave();
        self.save_settings();
    }
}

/// A dropped file's contents. The web build gets them only asynchronously (not yet read).
#[cfg(not(target_arch = "wasm32"))]
fn dropped_bytes(f: &(dyn egui::DroppedFile + Send + Sync)) -> Result<Vec<u8>, String> {
    f.bytes()
}

#[cfg(target_arch = "wasm32")]
fn dropped_bytes(_: &(dyn egui::DroppedFile + Send + Sync)) -> Result<Vec<u8>, String> {
    Err("dropping files isn't supported in the web version yet; paste the list instead".into())
}

/// `n` columns side by side, or on a phone-width screen one under the other (side by side
/// they overlap or squeeze the text to a few words a line). `f` draws column `col`.
fn columns_or_stack(ui: &mut Ui, n: usize, mut f: impl FnMut(usize, &mut Ui)) {
    if GuiApp::narrow(ui) {
        for col in 0..n {
            if col > 0 {
                ui.separator();
            }
            f(col, ui);
        }
    } else {
        ui.columns(n, |cols| {
            for (col, ui) in cols.iter_mut().enumerate() {
                f(col, ui);
            }
        });
    }
}

/// A table (Grid) that can be wider than a phone: on a phone it scrolls sideways on its
/// own, so it doesn't widen the page and push the text below it off the screen.
pub(super) fn wide_table<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    if GuiApp::narrow(ui) {
        ScrollArea::horizontal()
            .id_salt(id)
            .auto_shrink([false, true])
            .show(ui, add)
            .inner
    } else {
        add(ui)
    }
}

/// A small button on the desktop; on a phone a normal touch-sized one (a small button is
/// about 18 px tall there, too small for a finger).
pub(super) fn small_btn(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    if GuiApp::narrow(ui) {
        ui.button(text)
    } else {
        ui.small_button(text)
    }
}

/// A setting's value between - and + buttons, `step` at a time. True when it changed.
fn stepper(
    ui: &mut Ui,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    show: impl Fn(f32) -> String,
) -> bool {
    let old = *v;
    ui.horizontal(|ui| {
        // Filled: a menu's own buttons have no background until touched.
        let fill = Color32::from_gray(58);
        let button = |t: &str| egui::Button::new(t.to_string()).fill(fill).min_size(vec2(40.0, 36.0));
        if ui.add(button("-")).clicked() {
            *v = stepped(old, -step, &range);
        }
        ui.label(show(old));
        if ui.add(button("+")).clicked() {
            *v = stepped(old, step, &range);
        }
    });
    *v != old
}

/// The zoom for a game's card table on a screen `width` points wide at 100%: the chosen text
/// size, but never so large that less than 360 is left, where the boards don't fit (a phone at
/// 150% showed no lands).
fn table_zoom(text_scale: f32, width: f32) -> f32 {
    text_scale.min((width / 360.0).max(1.0))
}

/// The next multiple of `step` in its direction (113 and +10 -> 120), within the range.
fn stepped(v: f32, step: f32, range: &std::ops::RangeInclusive<f32>) -> f32 {
    let n = v / step.abs();
    let n = if step > 0.0 { (n + 0.01).floor() + 1.0 } else { (n - 0.01).ceil() - 1.0 };
    (n * step.abs()).clamp(*range.start(), *range.end())
}

/// A small - or + button: compact on the desktop, finger-sized on a phone.
fn step_button(ui: &mut Ui, text: &str) -> egui::Response {
    if GuiApp::narrow(ui) {
        ui.add(egui::Button::new(text).min_size(vec2(36.0, 36.0)))
    } else {
        ui.small_button(text)
    }
}

/// A page or section title: heading size, in bright text (the default heading colour is the
/// dim body grey, so titles looked disabled next to the gold section names).
pub(super) fn page_title(ui: &mut Ui, text: impl Into<String>) -> egui::Response {
    ui.label(RichText::new(text).heading().strong())
}

/// A row of text that wraps like a paragraph. `horizontal_wrapped` starts its rows at the
/// height of a button, which on a phone (taller touch buttons) left a gap after the first
/// line of a wrapped label; here the rows start at the height of a line of text.
pub(super) fn text_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        let line = ui.text_style_height(&egui::TextStyle::Body);
        ui.spacing_mut().interact_size.y = line;
        ui.horizontal_wrapped(add).inner
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_table_keeps_a_phones_width() {
        assert_eq!(table_zoom(1.5, 360.0), 1.0, "a phone at large text");
        assert_eq!(table_zoom(0.8, 390.0), 0.8, "smaller text stays");
        assert_eq!(table_zoom(1.0, 320.0), 1.0, "never below 100% on its own");
        assert_eq!(table_zoom(1.5, 1400.0), 1.5, "a computer keeps the chosen size");
    }

    #[test]
    fn a_step_lands_on_the_next_round_value_and_stays_in_range() {
        assert_eq!(stepped(100.0, 20.0, &(100.0..=240.0)), 120.0);
        assert_eq!(stepped(113.0, 10.0, &(100.0..=240.0)), 120.0);
        assert_eq!(stepped(113.0, -10.0, &(100.0..=240.0)), 110.0);
        assert_eq!(stepped(100.0, -10.0, &(100.0..=240.0)), 100.0);
        let mut v = 0.8f32;
        for want in [0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.8] {
            v = stepped(v, 0.1, &(0.8..=1.8));
            assert!((v - want).abs() < 0.001, "{v} is not {want}");
        }
    }
}
