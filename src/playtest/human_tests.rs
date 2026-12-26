//! The hand-played seat (`human`): scripted answers drive it through each kind of decision.

use super::combat::{Attack, Def};
use super::human::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn db() -> CardDb {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    CardDb::load(&dir.join("cards.json")).unwrap()
}

fn card(name: &str, cost: &str, ty: &str, text: &str, pt: Option<(&str, &str)>) -> Card {
    Card {
        name: name.into(),
        mana_cost: cost.into(),
        cmc: crate::card::symbols_in(cost)
            .iter()
            .map(|s| s.parse::<f32>().unwrap_or(1.0))
            .sum(),
        type_line: ty.into(),
        oracle_text: text.into(),
        power: pt.map(|x| x.0.into()),
        toughness: pt.map(|x| x.1.into()),
        ..Default::default()
    }
}

fn prep(cards: &[Card]) -> Prepared {
    Prepared {
        family: crate::playtest::new_family(),
        cards: cards.iter().map(compile).collect(),
        library: Vec::new(),
        commanders: Vec::new(),
        ai_flags: 0,
        ai_profile: 0,
    }
}

fn game<'a>(decks: &[&'a Prepared]) -> Game<'a> {
    let mut g = Game::new(decks, &Rules::default(), Rng::new(7));
    for p in g.players.iter_mut() {
        p.hand.clear();
        p.library = vec![0; 30].into();
        p.command.clear();
    }
    g.round = 3;
    g.log = Some(Vec::new());
    g
}

fn put(g: &mut Game, p: usize, idx: u16) -> u32 {
    let i = g.enter_card(p, idx, p, false).unwrap();
    g.perms[i].sick = false;
    let id = g.perms[i].id;
    g.run_pending();
    g.sba();
    id
}

/// The human plays seat 0, answering with `f`; returns the asks it saw.
pub(super) fn human(
    g: &mut Game,
    f: impl FnMut(&Ask, &GameView) -> Answer + 'static,
) -> Rc<std::cell::RefCell<Vec<Ask>>> {
    let io = FnIo::new(f);
    let asks = io.asks.clone();
    g.human = Some(Box::new(HumanLink::new(
        0,
        PlayOptions::default(),
        Box::new(io),
    )));
    asks
}

fn find(actions: &[ActOption], what: &str) -> Option<usize> {
    actions.iter().position(|a| a.label.contains(what))
}

fn named(g: &Game, p: usize, name: &str) -> usize {
    g.perms
        .iter()
        .filter(|x| x.ctrl as usize == p && g.perm_name(x) == name)
        .count()
}

#[test]
fn mulligans_and_bottoming_are_the_players_choice() {
    let mut d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    d.library = [vec![0u16; 30], vec![1u16; 30]].concat();
    let io = Rc::new(ScriptIo::new(vec![
        Answer::Yes(false),
        Answer::Yes(false),
        Answer::Yes(true),
        Answer::Pick(vec![0]),
    ]));
    let link = HumanLink::new(0, PlayOptions::default(), Box::new(SharedIo(io.clone())));
    let london = Rules { opening: crate::db::OpeningRule::London, ..Rules::default() };
    let g = Game::new_human(&[&d, &d], &london, Rng::new(3), link);
    assert_eq!(g.players[0].mulligans, 2);
    assert_eq!(
        g.players[0].hand.len(),
        6,
        "the free mulligan, then one to the bottom"
    );
    assert_eq!(g.players[0].library.len(), 54);
    let asks = io.asks.borrow();
    assert!(matches!(asks[0], Ask::Mulligan { mulligans: 0, .. }));
    assert!(matches!(asks[3], Ask::Pick { min: 1, max: 1, .. }));
}

#[test]
fn a_land_and_a_creature_paid_by_tapping_by_hand() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    g.players[0].hand = vec![0, 1];
    g.players[0].lands_played = 0;
    let cast = Rc::new(Cell::new(false));
    let c2 = cast.clone();
    let asks = human(&mut g, move |ask, view| match ask {
        Ask::Act { actions, .. } => {
            if let Some(k) = find(actions, "Play land") {
                Answer::Pick(vec![k])
            } else if let (Some(k), false) = (find(actions, "Cast Bear"), c2.get()) {
                c2.set(true);
                // Not paid yet: the engine asks for the mana.
                assert!(!actions[k].payable);
                assert_eq!(actions[k].missing, "{1}{G}");
                Answer::Pick(vec![k])
            } else {
                Answer::Pass
            }
        }
        Ask::Pay { .. } => {
            let s = view.sources.first().expect("an untapped Forest");
            Answer::Tap { id: s.id, color: 4 }
        }
        _ => Answer::Auto,
    });
    g.human_main(0, false);
    assert!(cast.get());
    assert_eq!(named(&g, 0, "Bear"), 1, "the Bear is cast");
    let forests: Vec<&Perm> = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 0 && x.is(T_LAND))
        .collect();
    assert_eq!(forests.len(), 2);
    assert!(
        forests.iter().all(|x| x.tapped),
        "both Forests tapped by hand"
    );
    let pays = asks
        .borrow()
        .iter()
        .filter(|a| matches!(a, Ask::Pay { .. }))
        .count();
    assert_eq!(pays, 2, "one Forest tapped per Pay question");
    assert!(g.log.as_ref().unwrap().iter().any(|l| l.contains("taps")));
}

/// A copy taken in a person's main phase plays it as a bot from the start: what the last bot
/// did, and couldn't do, in its own phase is not carried over.
#[test]
fn a_persons_main_phase_starts_afresh() {
    let d = prep(&[Card::basic_land("Forest", 'G')]);
    let mut g = game(&[&d, &d]);
    g.ext.at.actions = 30;
    g.ext.at.failed = vec!["a bot's play".into()];
    g.ext.at.done = true;
    human(&mut g, |_, _| Answer::Pass);
    g.human_main(0, false);
    assert_eq!((g.ext.at.actions, g.ext.at.done), (0, false));
    assert!(g.ext.at.failed.is_empty());
}

#[test]
fn tapped_mana_floats_until_the_phase_ends() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let f1 = put(&mut g, 0, 0);
    let f2 = put(&mut g, 0, 0);
    let f3 = put(&mut g, 0, 0);
    g.players[0].hand = vec![1];
    let step = Rc::new(Cell::new(0));
    let s2 = step.clone();
    human(&mut g, move |ask, _| {
        s2.set(s2.get() + 1);
        match (s2.get(), ask) {
            (1, _) => Answer::Tap { id: f1, color: 4 },
            (2, _) => Answer::Tap { id: f2, color: 4 },
            (3, _) => Answer::Tap { id: f3, color: 4 },
            (4, Ask::Act { actions, .. }) => {
                let k = find(actions, "Cast Bear").unwrap();
                assert!(actions[k].payable, "the pool pays for it");
                Answer::Pick(vec![k])
            }
            _ => Answer::Pass,
        }
    });
    g.human_main(0, false);
    assert_eq!(named(&g, 0, "Bear"), 1);
    assert!(
        g.log
            .as_ref()
            .unwrap()
            .iter()
            .any(|l| l.contains("mana pool empties ({G} unused)")),
        "the third {{G}} empties at the end of the phase"
    );
}

#[test]
fn removal_hits_the_target_the_player_picks_with_auto_tap() {
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Kill",
            "{1}{B}{B}",
            "Instant",
            "Destroy target creature.",
            None,
        ),
    ]);
    let d1 = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("7", "7")),
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    for _ in 0..3 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 1, 0);
    put(&mut g, 1, 1);
    g.players[0].hand = vec![1];
    let done = Rc::new(Cell::new(false));
    let d2 = done.clone();
    let asks = human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !d2.get() => {
            d2.set(true);
            Answer::AutoTap(find(actions, "Cast Kill").unwrap())
        }
        Ask::Pick {
            options, suggested, ..
        } => {
            // The bot would kill the Dragon; the player takes the Bear.
            assert!(options[suggested[0]].contains("Dragon"));
            Answer::Pick(vec![
                options.iter().position(|o| o.contains("Bear")).unwrap(),
            ])
        }
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert_eq!(named(&g, 1, "Bear"), 0, "the Bear is destroyed");
    assert_eq!(named(&g, 1, "Dragon"), 1);
    assert!(asks.borrow().iter().any(|a| matches!(a, Ask::Pick { .. })));
}

#[test]
fn attacks_go_to_the_defender_the_player_names() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    let bear = put(&mut g, 0, 1);
    let life = g.players[2].life;
    human(&mut g, move |ask, _| match ask {
        Ask::Attack {
            defenders,
            attackers,
            ..
        } => {
            assert_eq!(attackers[0].0, bear);
            let k = defenders.iter().position(|d| d.starts_with("P2")).unwrap();
            Answer::Attacks(vec![(bear, k)])
        }
        _ => Answer::Pass,
    });
    g.active = 0;
    g.combat(0);
    assert_eq!(g.players[2].life, life - 2, "P2 took the Bear's 2");
    assert_eq!(g.players[1].life, life);
}

#[test]
fn blocks_are_the_players_choice() {
    let d = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Knight",
            "{2}{W}",
            "Creature — Knight",
            "",
            Some(("4", "4")),
        ),
        card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let knight = put(&mut g, 0, 1);
    let ogre = put(&mut g, 1, 2);
    human(&mut g, move |ask, _| match ask {
        Ask::Block { blockers, .. } => {
            assert_eq!(blockers.len(), 2);
            Answer::Blocks(vec![(knight, ogre)])
        }
        _ => Answer::Pass,
    });
    let attacks = vec![Attack {
        attacker: ogre,
        def: Def::Player(0),
        blockers: Vec::new(),
        blocked: false,
    }];
    assert_eq!(g.human_blocks(0, &attacks), vec![(knight, ogre)]);
}

#[test]
fn a_may_ability_asks_the_player() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Scout",
            "{G}",
            "Creature — Elf Scout",
            "When this creature enters, you may draw a card.",
            Some(("1", "1")),
        ),
    ]);
    for (yes, drawn) in [(false, 0), (true, 1)] {
        let mut g = game(&[&d, &d]);
        let asks = human(&mut g, move |ask, _| match ask {
            Ask::YesNo { .. } => Answer::Yes(yes),
            _ => Answer::Pass,
        });
        put(&mut g, 0, 1);
        assert_eq!(g.players[0].hand.len(), drawn);
        assert_eq!(asks.borrow().len(), 1);
    }
}

#[test]
fn thanos_parity_is_the_players_choice() {
    let db = db();
    let d = prep(&[
        db.get("Thanos, the Mad Titan").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("7", "7")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let thanos = put(&mut g, 0, 0);
    put(&mut g, 1, 1);
    put(&mut g, 1, 2);
    // The bot would take the Dragon (odd); the player picks even.
    assert!(ai::best_parity(&g, 0, Some(thanos)).0);
    human(&mut g, |ask, _| match ask {
        Ask::Pick { options, .. } => {
            assert!(options[1].starts_with("Even (1 of theirs"));
            Answer::Pick(vec![1])
        }
        _ => Answer::Pass,
    });
    assert!(!g.h_parity(0, Some(thanos)).0);
}

#[test]
fn sandbox_edits_change_the_game_and_are_logged() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    human(&mut g, |_, _| Answer::Pass);
    g.players[0].hand = vec![1];
    g.apply_edit(&Edit::Move {
        from: Loc::Hand(0, 0),
        to: Dest::Battlefield,
    });
    assert_eq!(named(&g, 0, "Bear"), 1);
    let bear = g.perms.iter().find(|x| x.ctrl == 0).unwrap().id;
    g.apply_edit(&Edit::Counters {
        id: bear,
        plus: 2,
        other: 0,
    });
    assert_eq!(g.perms[g.idx(bear).unwrap()].p, 4);
    g.apply_edit(&Edit::Tap { id: bear });
    assert!(g.perms[g.idx(bear).unwrap()].tapped);
    g.apply_edit(&Edit::SetLife { player: 1, life: 7 });
    assert_eq!(g.players[1].life, 7);
    g.apply_edit(&Edit::Move {
        from: Loc::Perm(bear),
        to: Dest::Graveyard,
    });
    assert!(g.idx(bear).is_none());
    assert_eq!(g.players[0].graveyard, vec![1]);
    let edits = g
        .log
        .as_ref()
        .unwrap()
        .iter()
        .filter(|l| l.contains("[manual edit]"))
        .count();
    assert_eq!(edits, 5);
}

fn test_setup(db: &CardDb, seed: u64) -> Setup {
    let deck = "Commander\n1 Thanos, the Mad Titan\n\nDeck\n8 Swamp\n8 Forest\n7 Island\n\
                1 Sol Ring\n1 Arcane Signet\n4 Vampire Nighthawk\n4 Kree Commandos\n\
                4 Ultron Drone\n4 Kree Sentinel\n4 Hero's Downfall\n4 Photon Blast Barrage\n\
                2 Massacre Wurm\n4 Celebrate the Mountain-king\n";
    let _ = db;
    Setup {
        seed,
        seat: 0,
        opts: PlayOptions::default(),
        rules: Rules::default(),
        decks: (0..4)
            .map(|p| (format!("deck {}", p), deck.to_string()))
            .collect(),
        looked: Default::default(),
    }
}

#[test]
fn a_game_replays_exactly_from_its_answers() {
    let db = db();
    let setup = test_setup(&db, 11);
    // Played once with every question left to the bot...
    let io = Rc::new(ScriptIo::new(Vec::new()));
    let (w, answers, _) = play_with(&setup, &db, Box::new(SharedIo(io.clone())));
    let log = io.log.borrow().clone();
    assert!(!answers.is_empty());
    assert!(log.len() > 50);
    // ... and replayed from the recorded answers: the same game, line for line.
    let report = Report {
        note: String::new(),
        setup: setup.clone(),
        answers: answers.clone(),
    };
    let text = report_text(&report, None, "", &log);
    let back = parse_report(&text).expect("the replay data reads back");
    let again = replay(&back, &db);
    assert_eq!(log, again.log);
    assert!(again.crash.is_none());
    // A replay cut short stops at that question.
    let short = Report {
        answers: answers[..answers.len() / 2].to_vec(),
        ..report
    };
    let cut = replay(&short, &db);
    assert!(cut.log.len() < log.len() && cut.view.is_some());
    assert_eq!(cut.asks.len(), answers.len() / 2 + 1);
    assert!(
        cut.dump
            .as_deref()
            .is_some_and(|d| d.contains("== Battlefield"))
    );
    let _ = w;
}

/// Surveillance Room's filter by hand: tap the Mountain, then "{1}, {T}: Add one mana of
/// any color" pays the Rat's {B}.
#[test]
fn a_filter_land_pays_an_off_colour_spell_by_hand() {
    let db = db();
    let d = prep(&[
        db.get("Surveillance Room").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    let room = put(&mut g, 0, 0);
    let mountain = put(&mut g, 0, 1);
    g.players[0].hand = vec![2];
    let step = Rc::new(Cell::new(0));
    let s2 = step.clone();
    human(&mut g, move |ask, view| {
        s2.set(s2.get() + 1);
        match (s2.get(), ask) {
            (1, _) => {
                let s = view.sources.iter().find(|s| s.id == room).unwrap();
                assert_eq!(s.filter, Some((1, 1)), "the Room is shown as a filter");
                Answer::Tap {
                    id: mountain,
                    color: 3,
                }
            }
            (2, _) => Answer::Filter {
                id: room,
                colors: vec![2],
            },
            (3, Ask::Act { actions, .. }) => {
                let k = find(actions, "Cast Rat").unwrap();
                assert!(actions[k].payable, "{{B}} is in the pool");
                Answer::Pick(vec![k])
            }
            _ => Answer::Pass,
        }
    });
    g.human_main(0, false);
    assert_eq!(named(&g, 0, "Rat"), 1);
    assert!(g.perms.iter().filter(|x| x.is(T_LAND)).all(|x| x.tapped));
}

/// H.E.R.B.I.E. Scout Unit: "draw a card, then you may put a land card ..." - saying no
/// still draws the card.
#[test]
fn declining_herbies_land_still_draws() {
    let db = db();
    let d = prep(&[
        db.get("H.E.R.B.I.E. Scout Unit").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![1; 10].into();
    g.players[0].hand = vec![1];
    human(&mut g, move |ask, _| match ask {
        Ask::YesNo { .. } => Answer::Yes(false),
        _ => Answer::Auto,
    });
    put(&mut g, 0, 0);
    assert_eq!(g.players[0].hand.len(), 2, "the card is drawn");
    assert_eq!(
        named(&g, 0, "Forest"),
        0,
        "no land put onto the battlefield"
    );
}

// ---------------------------------------------------------------- choices the bots make by
// rule, asked of the player at the table

type Log = Rc<std::cell::RefCell<Vec<String>>>;

fn creature(name: &str, p: &str, t: &str) -> Card {
    card(name, "{1}{G}", "Creature — Bear", "", Some((p, t)))
}

/// An answer that goes against the bot wherever there is a choice: the first option it
/// didn't suggest (nothing, when it suggested every option and nothing is allowed), noted
/// in `log`. Yes to yes/no questions, the suggested number, costs paid automatically.
fn contrary(ask: &Ask, log: &Log) -> Answer {
    match ask {
        Ask::Pick {
            options,
            suggested,
            min,
            ..
        } => match (0..options.len()).find(|k| !suggested.contains(k)) {
            Some(k) => {
                log.borrow_mut().push(options[k].clone());
                Answer::Pick(vec![k])
            }
            None if *min == 0 => {
                log.borrow_mut().push("nothing".into());
                Answer::Pick(vec![])
            }
            None => Answer::Pick(suggested.clone()),
        },
        Ask::YesNo { .. } => Answer::Yes(true),
        Ask::Number { suggested, .. } => Answer::Num(*suggested),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    }
}

/// Seat 0 answers against the bot's advice (`contrary`); its first action is the one
/// labelled `what` (none for ""), paid automatically.
fn rebel(g: &mut Game, what: &'static str) -> Log {
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, what) {
            Some(k) if !what.is_empty() && !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        a => contrary(a, &l2),
    });
    log
}

fn picked(log: &Log, what: &str) -> bool {
    log.borrow().iter().any(|s| s.contains(what))
}

fn option(options: &[String], what: &str) -> usize {
    options
        .iter()
        .position(|o| o.contains(what))
        .unwrap_or_else(|| panic!("no option {:?} in {:?}", what, options))
}

/// Puts the ability of permanent `id` whose text contains `what` on the stack and resolves it.
fn fire(g: &mut Game, id: u32, what: &str) {
    let i = g.idx(id).unwrap();
    let k = g
        .abilities_of(&g.perms[i])
        .iter()
        .position(|a| a.text.contains(what))
        .unwrap_or_else(|| panic!("no ability with {:?}", what));
    g.pending.push(Pending {
        ctrl: g.perms[i].ctrl,
        source: Some(id),
        card: g.perms[i].card.unwrap(),
        back: g.perms[i].transformed,
        ability: k as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: false,
        that_player: None,
        reflexive: false,
    });
    g.run_pending();
    g.sba();
}

fn perm(g: &Game, id: u32) -> Perm {
    g.perms[g.idx(id).expect("on the battlefield")].clone()
}

fn name_of(g: &Game, p: usize, c: u16) -> String {
    g.players[p].cards[c as usize].name.clone()
}

#[test]
fn duress_takes_the_card_the_player_chooses() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Duress").unwrap().clone(),
    ]);
    let d1 = prep(&[
        card("Ring", "{2}", "Artifact", "", None),
        card("Charm", "{1}{U}", "Instant", "Draw a card.", None),
    ]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![0, 1];
    let log = rebel(&mut g, "Cast Duress");
    g.human_main(0, false);
    let gy = g.players[1].graveyard.clone();
    assert_eq!(gy.len(), 1, "one card discarded");
    assert!(
        picked(&log, &name_of(&g, 1, gy[0])),
        "the one not suggested"
    );
}

/// The question says what makes you discard: the spell it is a cost of, the card whose ability
/// resolves, or the hand limit.
#[test]
fn a_discard_says_what_makes_you() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Thrill",
            "{1}{R}",
            "Instant",
            "As an additional cost to cast this spell, discard a card.\nDraw two cards.",
            None,
        ),
        card("Looter", "{1}{R}", "Creature — Rogue", "When Looter enters, draw a card, then discard a card.", Some(("1", "1"))),
    ]);
    let prompts = |hand: Vec<u16>, what: &'static str| {
        let mut g = game(&[&d, &d]);
        put(&mut g, 0, 0);
        put(&mut g, 0, 0);
        g.active = 0;
        g.players[0].lands_played = 1;
        g.players[0].hand = hand;
        let done = Cell::new(false);
        let asks = human(&mut g, move |ask, _| match ask {
            Ask::Act { actions, .. } => match find(actions, what) {
                Some(k) if !what.is_empty() && !done.replace(true) => Answer::AutoTap(k),
                _ => Answer::Pass,
            },
            _ => Answer::Auto,
        });
        if what.is_empty() {
            g.cleanup(0);
        } else {
            g.human_main(0, false);
        }
        let asks = asks.borrow();
        asks.iter()
            .filter_map(|a| match a {
                Ask::Pick { prompt, .. } if prompt.to_lowercase().contains("discard") => Some(prompt.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(prompts(vec![1, 0, 0, 0, 0, 0, 0], "Cast Thrill"), ["Thrill: discard a card"]);
    assert_eq!(prompts(vec![2, 0, 0], "Cast Looter"), ["Looter: discard a card"]);
    let limit = "Discard a card (your turn is over: down to 7 cards)";
    assert_eq!(prompts(vec![0; 9], ""), [limit, limit]);
}

#[test]
fn fiery_annihilation_exiles_the_equipment_the_player_names() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Fiery Annihilation").unwrap().clone(),
    ]);
    let d1 = prep(&[
        creature("Giant", "7", "7"),
        card("Sword", "{3}", "Artifact — Equipment", "Equip {2}", None),
        card("Axe", "{1}", "Artifact — Equipment", "Equip {1}", None),
    ]);
    let mut g = game(&[&d0, &d1]);
    for _ in 0..3 {
        put(&mut g, 0, 0);
    }
    let giant = put(&mut g, 1, 0);
    for idx in [1, 2] {
        let e = put(&mut g, 1, idx);
        let i = g.idx(e).unwrap();
        g.perms[i].attached = Some(giant);
    }
    g.players[0].hand = vec![1];
    let log = rebel(&mut g, "Cast Fiery");
    g.human_main(0, false);
    let left: Vec<String> = g
        .perms
        .iter()
        .filter(|x| x.is(T_EQUIPMENT))
        .map(|x| g.perm_name(x))
        .collect();
    assert_eq!(left.len(), 1, "one Equipment exiled: {:?}", log.borrow());
    assert!(!picked(&log, &left[0]), "the one picked is the one gone");
}

#[test]
fn chandras_damage_is_divided_by_the_player() {
    let db = db();
    let d0 = prep(&[db.get("Chandra, Flameshaper").unwrap().clone()]);
    let d1 = prep(&[creature("Cub", "2", "2"), creature("Giant", "8", "8")]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let ch = put(&mut g, 0, 0);
    let i = g.idx(ch).unwrap();
    g.perms[i].loyalty = 6;
    let cub = put(&mut g, 1, 0);
    let giant = put(&mut g, 1, 1);
    human(&mut g, |ask, _| match ask {
        Ask::Pick { options, .. } => {
            Answer::Pick(vec![option(options, "Cub"), option(options, "Giant")])
        }
        Ask::Number { .. } => Answer::Num(1),
        _ => Answer::Pass,
    });
    let k = g
        .abilities_of(&g.perms[i])
        .iter()
        .position(|a| a.trig == Trig::Loyalty(-4))
        .unwrap();
    assert!(g.activate(0, ch, k));
    g.run_pending();
    // The bot would kill the Cub and waste the rest; the player wounds both.
    assert_eq!((perm(&g, cub).damage, perm(&g, giant).damage), (1, 7));
}

#[test]
fn thirst_for_knowledge_keeps_the_artifact_if_the_player_says_so() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Thirst for Knowledge").unwrap().clone(),
        card("Ring", "{2}", "Artifact", "", None),
        creature("Cub", "2", "2"),
    ]);
    let mut g = game(&[&d0, &d0]);
    for _ in 0..3 {
        put(&mut g, 0, 0);
    }
    g.players[0].hand = vec![1, 2];
    g.players[0].library = vec![3; 10].into();
    let done = Cell::new(false);
    let asks = human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::AutoTap(find(actions, "Cast Thirst").unwrap())
        }
        Ask::Pick { prompt, .. } if prompt.contains("artifact card instead") => {
            Answer::Pick(vec![])
        }
        Ask::Pick { options, .. } => Answer::Pick(vec![option(options, "Cub")]),
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert!(g.players[0].hand.contains(&2), "the Ring is kept");
    assert_eq!(g.players[0].hand.len(), 2, "two cards discarded instead");
    assert!(
        asks.borrow()
            .iter()
            .any(|a| matches!(a, Ask::Pick { prompt, .. } if prompt.contains("artifact card")))
    );
}

#[test]
fn perforating_artist_lets_the_player_take_the_loss() {
    let db = db();
    let d0 = prep(&[creature("Cub", "2", "2"), creature("Spare", "1", "1")]);
    let d1 = prep(&[db.get("Perforating Artist").unwrap().clone()]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1];
    let artist = put(&mut g, 1, 0);
    g.active = 1;
    g.players[1].attacked_this_turn = true;
    let life = g.players[0].life;
    // Sacrifice nothing, discard nothing.
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { .. } => Answer::Pick(vec![]),
        Ask::YesNo { suggested, .. } => Answer::Yes(!suggested),
        _ => Answer::Pass,
    });
    fire(&mut g, artist, "loses 3 life");
    assert_eq!(g.players[0].life, life - 3);
    assert_eq!((named(&g, 0, "Cub"), g.players[0].hand.len()), (1, 1));
    assert_eq!(asks.borrow().len(), 2, "sacrifice? discard?");
}

#[test]
fn fblthp_finds_the_lands_the_player_picks() {
    let db = db();
    let d = prep(&[
        db.get("Fblthp, Knows the Way").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Island", 'U'),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![1, 1, 2, 2, 3, 3].into();
    let log = rebel(&mut g, "");
    g.entering_x = Some(2);
    g.cur_x = Some(2);
    put(&mut g, 0, 0);
    let hand = g.players[0].hand.clone();
    assert_eq!(hand.len(), 2);
    assert_ne!(hand[0], hand[1], "different names");
    assert!(hand.iter().all(|&c| picked(&log, &name_of(&g, 0, c))));
}

#[test]
fn deadly_brew_returns_the_card_the_player_picks() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Forest", 'G'),
        db.get("Deadly Brew").unwrap().clone(),
        creature("Cub", "2", "2"),
        card("Ring", "{2}", "Artifact", "", None),
        card("Orb", "{4}", "Artifact", "", None),
    ]);
    let d1 = prep(&[creature("Bruin", "3", "3")]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 3);
    put(&mut g, 1, 0);
    g.players[0].hand = vec![2];
    g.players[0].graveyard = vec![4, 5];
    let log = rebel(&mut g, "Cast Deadly Brew");
    g.human_main(0, false);
    assert_eq!(named(&g, 0, "Cub") + named(&g, 1, "Bruin"), 0);
    let hand = g.players[0].hand.clone();
    assert_eq!(hand.len(), 1, "one card returned: {:?}", log.borrow());
    assert!(hand[0] != 3 && picked(&log, &name_of(&g, 0, hand[0])));
}

#[test]
fn call_damage_control_returns_the_card_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Call Damage Control").unwrap().clone(),
        card("Ring", "{2}", "Artifact", "", None),
        creature("Cub", "2", "2"),
        card("Orb", "{4}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1];
    g.players[0].graveyard = vec![2, 3, 4];
    let log = rebel(&mut g, "Cast Call Damage Control");
    g.human_main(0, false);
    let hand = g.players[0].hand.clone();
    assert_eq!(hand.len(), 1, "one mode, one card: {:?}", log.borrow());
    assert!(picked(&log, &name_of(&g, 0, hand[0])));
}

#[test]
fn taskmaster_copies_the_creature_the_player_names() {
    let db = db();
    let d = prep(&[
        db.get("Taskmaster, Mercenary Mimic").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Wurm", "7", "7"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let task = put(&mut g, 0, 0);
    put(&mut g, 1, 1);
    g.players[1].graveyard = vec![2];
    human(&mut g, |ask, _| match ask {
        Ask::Pick {
            options, suggested, ..
        } => {
            assert!(options[suggested[0]].contains("Wurm"), "the bot's choice");
            Answer::Pick(vec![option(options, "Cub")])
        }
        _ => Answer::Pass,
    });
    fire(&mut g, task, "becomes a copy");
    assert_eq!((perm(&g, task).base_p, perm(&g, task).base_t), (2, 2));
}

#[test]
fn last_light_fetches_the_dragon_the_player_wants() {
    let db = db();
    let dragon = |name: &str| {
        card(
            name,
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        )
    };
    let d = prep(&[
        db.get("Last Light of Durin's Day").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        dragon("Smaug"),
        dragon("Scatha"),
    ]);
    let mut g = game(&[&d, &d]);
    let light = put(&mut g, 0, 0);
    let i = g.idx(light).unwrap();
    g.perms[i].other_counters = 5;
    g.players[0].hand = vec![2];
    g.players[0].library = vec![3; 5].into();
    // Not the Dragon in hand: one from the library.
    human(&mut g, |ask, _| match ask {
        Ask::Pick { prompt, .. } if prompt.contains("from your hand") => Answer::Pick(vec![]),
        Ask::Pick { .. } => Answer::Pick(vec![0]),
        Ask::YesNo { .. } => Answer::Yes(true),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 1);
    assert_eq!((named(&g, 0, "Scatha"), named(&g, 0, "Smaug")), (1, 0));
    assert_eq!(g.players[0].hand, vec![2]);
}

#[test]
fn vision_quest_searches_where_the_player_says() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        Card::basic_land("Mountain", 'R'),
        db.get("Vision Quest").unwrap().clone(),
        card(
            "Golem",
            "{2}",
            "Artifact Creature — Golem",
            "",
            Some(("3", "3")),
        ),
        card(
            "Myr",
            "{2}",
            "Artifact Creature — Myr",
            "",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    for idx in [0, 0, 1, 1] {
        put(&mut g, 0, idx);
    }
    g.players[0].hand = vec![2];
    g.players[0].graveyard = vec![3];
    g.players[0].library = vec![4; 5].into();
    let done = Cell::new(false);
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::AutoTap(find(actions, "Cast Vision Quest").unwrap())
        }
        Ask::Number { .. } => Answer::Num(2),
        // The bot would take the Golem from the graveyard.
        Ask::Pick {
            prompt, suggested, ..
        } if prompt.contains("from your graveyard") => {
            assert_eq!(suggested, &vec![0]);
            Answer::Pick(vec![])
        }
        Ask::Pick { .. } => Answer::Pick(vec![0]),
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert_eq!((named(&g, 0, "Myr"), named(&g, 0, "Golem")), (1, 0));
    assert!(g.players[0].graveyard.contains(&3));
}

#[test]
fn the_dueling_arena_prepares_the_creature_the_player_targets() {
    let db = db();
    let d = prep(&[
        db.get("Hexhaven Dueling Arena").unwrap().clone(),
        db.get("Blossom-Blessed Angel").unwrap().clone(),
        db.get("Emergency Phytomedic").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let ids = [put(&mut g, 0, 1), put(&mut g, 0, 2)];
    for _ in 0..4 {
        put(&mut g, 0, 3);
    }
    for x in g.perms.iter_mut() {
        x.prepared = false;
    }
    let log = rebel(&mut g, "{4}, {t}");
    g.human_main(0, false);
    let now: Vec<bool> = ids.iter().map(|&id| perm(&g, id).prepared).collect();
    assert_eq!(now, vec![false, true], "{:?}", log.borrow());
    assert!(picked(&log, "Phytomedic"));
}

#[test]
fn thorin_attaches_what_the_player_chooses() {
    let db = db();
    let d = prep(&[
        db.get("Thorin, Mountain-king").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Knight", "4", "4"),
        card("Sword", "{3}", "Artifact — Equipment", "Equip {2}", None),
        card("Axe", "{1}", "Artifact — Equipment", "Equip {1}", None),
    ]);
    let mut g = game(&[&d, &d]);
    let cub = put(&mut g, 0, 1);
    let knight = put(&mut g, 0, 2);
    let sword = put(&mut g, 0, 3);
    let axe = put(&mut g, 0, 4);
    let i = g.idx(sword).unwrap();
    g.perms[i].attached = Some(knight);
    put(&mut g, 1, 2);
    // The Cub, with the Sword off the Knight too (the bot only moves loose Equipment).
    human(&mut g, |ask, _| match ask {
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("Attach to which") => Answer::Pick(vec![option(options, "Cub")]),
        Ask::Pick {
            prompt,
            options,
            suggested,
            ..
        } if prompt.contains("any number of Equipment") => {
            assert_eq!(suggested.len(), 1);
            Answer::Pick((0..options.len()).collect())
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    assert_eq!(perm(&g, sword).attached, Some(cub));
    assert_eq!(perm(&g, axe).attached, Some(cub));
}

#[test]
fn zul_ashur_lets_the_player_name_the_zombie() {
    let db = db();
    let zombie =
        |name: &str, cost: &str| card(name, cost, "Creature — Zombie", "", Some(("2", "2")));
    let d = prep(&[
        db.get("Zul Ashur, Lich Lord").unwrap().clone(),
        zombie("Ghoul", "{1}{B}"),
        zombie("Lich", "{3}{B}"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[0].graveyard = vec![1, 2];
    let log = rebel(&mut g, "zombie creature card");
    g.human_main(0, false);
    let recast = g.players[0].recast.clone();
    assert_eq!(recast.len(), 1, "{:?}", log.borrow());
    assert!(picked(&log, &name_of(&g, 0, recast[0])));
}

/// An announced target is asked for once, as the ability goes on the stack: not again as it
/// resolves, where the answer would be ignored.
#[test]
fn an_announced_target_is_asked_for_once() {
    let db = db();
    let mut wrong: Vec<String> = Vec::new();
    for (name, words) in [
        ("Zul Ashur, Lich Lord", "you may cast target"),
        ("Stingcaster Mage", "gains flashback"),
        ("Sphinx of Forgotten Lore", "gains flashback"),
        ("Night Nurse, Healer of Heroes", "put there from anywhere this turn"),
        ("Alesha, Who Laughs at Fate", "return target creature card"),
        ("Graft Surgeon", "put its counters on"),
        ("Mabel, Bitter Recluse", "remove up to three"),
        ("Galion, Elvenking's Butler", "become equal to ~'s"),
        ("Raft Security Officer", "tap target creature"),
        ("Sower of Chaos", "can't block this turn"),
        ("Teyo, Lightshield Expert", "gains hexproof"),
        ("Halana and Alena, Partners", "where x is ~'s power"),
        ("The Mighty Thor, Jane Foster", "nontoken artifact or creature"),
        ("The Theorist, Jace Beleren", "for each opponent, return"),
        ("Living Library", "choose target creature or planeswalker"),
        ("Vraska, the Cutting Glare", "destroy target permanent"),
        ("Hall of Echoes", "becomes a copy of target creature"),
        ("Absorbing Man", "becomes a copy of up to one target"),
        ("Paradox Shaper", "on the bottom of your library"),
        ("Zimone, Paradox Sculptor", "double the number"),
        ("Immersturm Predator", "exile up to one target card"),
        ("Cloak and Dagger, Entwined", "choose target opponent"),
        // (Modal: the mode, then its target.)
        ("Divining Duelist", "choose one"),
        ("Elven Raft-Steerer", "choose one"),
    ] {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            creature("Cub", "2", "2"),
            creature("Bruin", "3", "3"),
            card("Ghoul", "{1}{B}", "Creature \u{2014} Zombie", "", Some(("2", "2"))),
            card("Lich", "{1}{B}", "Creature \u{2014} Zombie", "", Some(("2", "2"))),
            card("Bolt", "{R}", "Instant", "Bolt deals 3 damage to any target.", None),
            card("Shock", "{R}", "Instant", "Shock deals 2 damage to any target.", None),
            db.get("Forest").unwrap().clone(),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].attacked_this_turn = true;
        for _ in 0..6 {
            put(&mut g, 0, 7);
        }
        let src = put(&mut g, 0, 0);
        for p in [0, 1] {
            for c in [1, 2] {
                let id = put(&mut g, p, c);
                let i = g.idx(id).unwrap();
                g.perms[i].counters = 2;
            }
        }
        let dead: Vec<u32> = [3, 4].map(|c| put(&mut g, 0, c)).into();
        g.destroy_all(&dead);
        g.players[0].graveyard.extend([5, 6]);
        let log = rebel(&mut g, "");
        fire(&mut g, src, words);
        if log.borrow().len() != 1 + words.starts_with("choose one") as usize {
            wrong.push(format!("{name}: {:?}", log.borrow()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn mabel_removes_counters_from_the_permanent_the_player_targets() {
    let db = db();
    let d0 = prep(&[db.get("Mabel, Bitter Recluse").unwrap().clone()]);
    let d1 = prep(&[creature("Cub", "2", "2"), creature("Bruin", "3", "3")]);
    let mut g = game(&[&d0, &d1]);
    let cub = put(&mut g, 1, 0);
    let bruin = put(&mut g, 1, 1);
    for (id, n) in [(cub, 1), (bruin, 3)] {
        let i = g.idx(id).unwrap();
        g.perms[i].counters = n;
    }
    // The bot would strip the Bruin's three.
    let log = rebel(&mut g, "");
    put(&mut g, 0, 0);
    assert!(picked(&log, "Cub"));
    assert_eq!((perm(&g, cub).counters, perm(&g, bruin).counters), (0, 3));
}

#[test]
fn soul_shackled_zombie_exiles_the_cards_the_player_names() {
    let db = db();
    let d0 = prep(&[db.get("Soul-Shackled Zombie").unwrap().clone()]);
    let d1 = prep(&[
        creature("Cub", "2", "2"),
        card(
            "Bolt",
            "{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.players[1].graveyard = vec![0, 1];
    let life = g.players[1].life;
    let n = Cell::new(0);
    human(&mut g, move |ask, _| match ask {
        Ask::Pick {
            prompt,
            options,
            suggested,
            ..
        } if prompt.contains("graveyard") => {
            n.set(n.get() + 1);
            if n.get() == 1 {
                assert!(
                    options[suggested[0]].contains("Cub"),
                    "a creature card first"
                );
                Answer::Pick(vec![option(options, "Bolt")])
            } else {
                Answer::Pick(vec![])
            }
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::YesNo { .. } => Answer::Yes(true),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    assert_eq!(g.players[1].graveyard, vec![0], "only the Bolt is exiled");
    assert_eq!(g.players[1].life, life, "no creature card, no drain");
}

#[test]
fn zimone_doubles_the_counters_the_player_points_at() {
    let db = db();
    let d = prep(&[
        db.get("Zimone, Paradox Sculptor").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Island", 'U'),
        creature("Cub", "2", "2"),
        creature("Bruin", "3", "3"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    let ids = [put(&mut g, 0, 3), put(&mut g, 0, 4), put(&mut g, 0, 5)];
    for (id, n) in ids.iter().zip([3, 2, 1]) {
        let i = g.idx(*id).unwrap();
        g.perms[i].counters = n;
    }
    let done = Cell::new(false);
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::AutoTap(find(actions, "double the number").unwrap())
        }
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("Double the counters") => {
            Answer::Pick(vec![option(options, "Kodiak")])
        }
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    let now: Vec<i16> = ids.iter().map(|&id| perm(&g, id).counters).collect();
    assert_eq!(
        now,
        vec![3, 2, 2],
        "only the Kodiak's, not the two biggest piles"
    );
}

#[test]
fn rick_jones_takes_the_milled_card_the_player_picks() {
    let db = db();
    let d = prep(&[
        db.get("Rick Jones, Destined Sidekick").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        card(
            "Cap",
            "{1}{W}",
            "Creature — Human Hero",
            "",
            Some(("2", "2")),
        ),
        card("Halo", "{3}{W}", "Enchantment", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    for _ in 0..3 {
        put(&mut g, 0, 1);
    }
    g.players[0].library = vec![2, 3, 2, 3].into();
    let log = rebel(&mut g, "mill four");
    g.human_main(0, false);
    let hand = g.players[0].hand.clone();
    assert_eq!(hand.len(), 1, "{:?}", log.borrow());
    assert!(picked(&log, &name_of(&g, 0, hand[0])));
}

#[test]
fn gollums_odd_or_even_is_the_players_choice() {
    let db = db();
    let d = prep(&[db.get("Gollum, Riddle Master").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick {
            options, suggested, ..
        } => {
            assert_eq!((options[0].as_str(), suggested[0]), ("Odd", 0));
            Answer::Pick(vec![1])
        }
        _ => Answer::Pass,
    });
    let id = put(&mut g, 0, 0);
    assert_eq!(g.ext.parity_chosen.last(), Some(&(id, false)));
    assert_eq!(asks.borrow().len(), 1);
}

#[test]
fn the_creature_type_is_the_players_choice() {
    let db = db();
    let d = prep(&[
        db.get("Adaptive Automaton").unwrap().clone(),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
        card("Goblin", "{R}", "Creature — Goblin", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    put(&mut g, 0, 1);
    let goblin = put(&mut g, 0, 2);
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick {
            options, suggested, ..
        } => {
            assert_eq!(options[suggested[0]], "elf");
            Answer::Pick(vec![option(options, "goblin")])
        }
        _ => Answer::Pass,
    });
    let auto = put(&mut g, 0, 0);
    assert_eq!(asks.borrow().len(), 1, "asked once");
    assert!(perm(&g, auto).subtypes.iter().any(|s| s == "goblin"));
    assert_eq!(perm(&g, goblin).p, 2, "the Goblin gets its +1/+1");
}

#[test]
fn a_granted_loyalty_ability_is_an_action_paid_by_the_walker_the_player_names() {
    let db = db();
    let d = prep(&[
        db.get("Way of the Wildspeaker").unwrap().clone(),
        db.get("Chandra, Flameshaper").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let ch = put(&mut g, 0, 1);
    let i = g.idx(ch).unwrap();
    g.perms[i].loyalty = 6;
    // The bot would have the Jace token (7) pay. The granted ability is each planeswalker's
    // own: one action on the Jace token, one on Chandra, and the player takes Chandra's.
    let seen: Rc<RefCell<Vec<String>>> = Default::default();
    let (s2, done) = (seen.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            s2.borrow_mut().extend(actions.iter().map(|a| a.label.clone()));
            let k = actions
                .iter()
                .position(|a| a.label.starts_with("Chandra") && a.label.contains("4/4 green beast"))
                .expect("Chandra has the Way's ability");
            Answer::AutoTap(k)
        }
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    let labels = seen.borrow();
    assert!(labels.iter().any(|l| l.starts_with("Jace: [-4]")), "{:?}", labels);
    assert!(!labels.iter().any(|l| l.starts_with("Way of the Wildspeaker: [-4]")), "{:?}", labels);
    assert_eq!(perm(&g, ch).loyalty, 2);
    assert_eq!(g.perms.iter().filter(|x| x.is_creature()).count(), 1);
}

#[test]
fn way_of_the_deathbringer_sacrifices_what_the_player_picks() {
    let db = db();
    let d = prep(&[
        db.get("Way of the Deathbringer").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Knight", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    let log = rebel(&mut g, "you may sacrifice a creature");
    g.human_main(0, false);
    let left = [named(&g, 0, "Cub"), named(&g, 0, "Knight")];
    assert_eq!(left.iter().sum::<usize>(), 1, "{:?}", log.borrow());
    assert!(picked(&log, if left[0] == 0 { "Cub" } else { "Knight" }));
    assert_eq!(g.perms.iter().filter(|x| x.is_creature()).count(), 2);
}

#[test]
fn yuriko_shuts_the_players_actions_during_combat() {
    let db = db();
    let d = prep(&[
        db.get("Yuriko, Blade of the Mighty").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        card("Opt", "{U}", "Instant", "Draw a card.\nCycling {1}", None),
    ]);
    for combat in [false, true] {
        let mut g = game(&[&d, &d]);
        put(&mut g, 1, 0);
        put(&mut g, 0, 1);
        put(&mut g, 0, 1);
        g.players[0].hand = vec![2];
        g.in_combat = combat;
        let asks = human(&mut g, |_, _| Answer::Pass);
        g.human_window(0, "a window", |_| {});
        let labels: Vec<String> = asks
            .borrow()
            .iter()
            .flat_map(|a| match a {
                Ask::Act { actions, .. } => actions.iter().map(|x| x.label.clone()).collect(),
                _ => Vec::new(),
            })
            .collect();
        if combat {
            assert!(labels.is_empty(), "nothing to do: {:?}", labels);
        } else {
            for what in ["Cast Opt", "Cycle Opt"] {
                assert!(labels.iter().any(|l| l.starts_with(what)), "{:?}", labels);
            }
        }
    }
}

#[test]
fn an_aura_goes_on_the_permanent_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Tower", "", "Land", "{T}: Add {C}.", None),
        db.get("New Horizons").unwrap().clone(),
        creature("Cub", "2", "2"),
    ]);
    let mut g = game(&[&d, &d]);
    for _ in 0..4 {
        put(&mut g, 0, 0);
    }
    let tower = put(&mut g, 0, 1);
    put(&mut g, 0, 3);
    g.players[0].hand = vec![2];
    let done = Cell::new(false);
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::AutoTap(find(actions, "Cast New Horizons").unwrap())
        }
        Ask::Pick {
            prompt,
            options,
            suggested,
            ..
        } if prompt.contains("enchant which") => {
            assert!(
                options[suggested[0]].contains("Forest"),
                "a basic for the bot"
            );
            Answer::Pick(vec![option(options, "Tower")])
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    let aura = g.perms.iter().find(|x| x.is(T_AURA)).expect("the Aura");
    assert_eq!(aura.attached, Some(tower));
}

#[test]
fn the_roads_pump_goes_to_the_creature_the_player_targets() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        creature("Cub", "2", "2"),
        creature("Bruin", "3", "3"),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    let cub = put(&mut g, 0, 1);
    let bruin = put(&mut g, 0, 2);
    g.ext.attack_plains_pumps.push(0);
    human(&mut g, move |ask, _| match ask {
        Ask::Attack { .. } => Answer::Attacks(vec![(cub, 0)]),
        Ask::Pick {
            prompt,
            options,
            suggested,
            ..
        } if prompt.contains("gets +2/+2") => {
            assert!(
                options[suggested[0]].contains("Cub"),
                "the attacker for the bot"
            );
            Answer::Pick(vec![option(options, "Bruin")])
        }
        _ => Answer::Pass,
    });
    g.active = 0;
    g.combat(0);
    assert_eq!((perm(&g, bruin).temp_p, perm(&g, cub).temp_p), (2, 0));
}

#[test]
fn the_player_chooses_what_blocks_a_creature_that_must_be_blocked() {
    let d0 = prep(&[creature("Cub", "2", "2"), creature("Knight", "4", "4")]);
    let d1 = prep(&[card(
        "Wurm",
        "{5}{G}",
        "Creature — Wurm",
        "Trample",
        Some(("8", "8")),
    )]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let wurm = put(&mut g, 1, 0);
    g.ext.must_be_blocked.push(wurm);
    // The bot's Wurm must attack for the block to be asked: the race hold (adopted) would
    // keep it home against the Cub and the Knight, so this seat plays without it.
    g.players[1].ai_flags = crate::playtest::ai::exp::RACE_HOLD;
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Block { .. } => Answer::Blocks(vec![]),
        Ask::Pick { prompt, .. } if prompt.contains("must be blocked") => contrary(ask, &l2),
        _ => Answer::Pass,
    });
    g.active = 1;
    g.combat(1);
    // The bot would throw the Cub in front of it.
    assert!(picked(&log, "Knight"), "{:?}", log.borrow());
    assert_eq!((named(&g, 0, "Cub"), named(&g, 0, "Knight")), (1, 0));
}

#[test]
fn command_beacon_is_an_action_for_the_player() {
    let db = db();
    let d = prep(&[
        db.get("Command Beacon").unwrap().clone(),
        creature("Cub", "2", "2"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[0].command = vec![(1, 1)];
    rebel(&mut g, "put your commander");
    g.human_main(0, false);
    assert_eq!(g.players[0].hand, vec![1]);
    assert!(g.players[0].command.is_empty());
    assert_eq!(named(&g, 0, "Command Beacon"), 0);
}

#[test]
fn returning_ones_own_permanent_is_the_players_pick() {
    let db = db();
    for (name, what) in [
        ("Mischievous Pup", ""),
        (
            "Rescue Girl, First Responder",
            "return another target permanent",
        ),
    ] {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            card("Ring", "{2}", "Artifact", "", None),
            creature("Kodiak", "4", "4"),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        put(&mut g, 0, 1);
        put(&mut g, 0, 2);
        let log = rebel(&mut g, what);
        put(&mut g, 0, 0);
        if !what.is_empty() {
            g.human_main(0, false);
        }
        let hand = g.players[0].hand.clone();
        assert_eq!(hand.len(), 1, "{}: {:?}", name, log.borrow());
        assert!(picked(&log, &name_of(&g, 0, hand[0])), "{}", name);
    }
}

#[test]
fn one_or_two_targets_may_be_just_one() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Velvetwing Butterflies").unwrap().clone(),
    ]);
    let d1 = prep(&[creature("Cub", "2", "2"), creature("Bruin", "3", "3")]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    let cub = put(&mut g, 1, 0);
    let bruin = put(&mut g, 1, 1);
    g.players[0].hand = vec![1];
    let done = Cell::new(false);
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::AutoTap(find(actions, "Cast Gaze in Wonder").unwrap())
        }
        Ask::Pick {
            options, min, max, ..
        } => {
            assert_eq!((*min, *max), (1, 2));
            Answer::Pick(vec![option(options, "Bruin")])
        }
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert!(perm(&g, bruin).tapped && !perm(&g, cub).tapped);
}

#[test]
fn spider_woman_freezes_the_creature_the_player_targets() {
    let db = db();
    let d0 = prep(&[db.get("Spider-Woman, Secret Agent").unwrap().clone()]);
    let d1 = prep(&[creature("Cub", "2", "2"), creature("Kodiak", "4", "4")]);
    let mut g = game(&[&d0, &d1]);
    let cub = put(&mut g, 1, 0);
    put(&mut g, 1, 1);
    let log = rebel(&mut g, "");
    put(&mut g, 0, 0);
    assert!(picked(&log, "Cub"), "{:?}", log.borrow());
    assert!(perm(&g, cub).tapped && g.cant_become_untapped(cub));
}

#[test]
fn the_player_is_offered_the_new_counterspells() {
    let db = db();
    for name in [
        "Thranduil's Decree",
        "Voracious Greatshark",
        "Bilbo's Gambit",
    ] {
        let d0 = prep(&[
            Card::basic_land("Island", 'U'),
            Card::basic_land("Plains", 'W'),
            db.get(name).unwrap().clone(),
        ]);
        let d1 = prep(&[creature("Cub", "2", "2"), Card::basic_land("Forest", 'G')]);
        let mut g = game(&[&d0, &d1]);
        for idx in [0, 0, 0, 0, 1, 1] {
            put(&mut g, 0, idx);
        }
        put(&mut g, 1, 1);
        put(&mut g, 1, 1);
        g.players[0].hand = vec![2];
        g.players[1].hand = vec![0];
        g.active = 1;
        let asks = human(&mut g, |ask, _| match ask {
            Ask::YesNo { prompt, .. } => {
                assert!(prompt.contains("Counter it with"), "{}", prompt);
                Answer::Yes(true)
            }
            Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
        assert_eq!(named(&g, 1, "Cub"), 0, "{}: countered", name);
        assert!(!asks.borrow().is_empty(), "{}: asked", name);
        match name {
            "Thranduil's Decree" => assert_eq!(g.players[0].playable.len(), 1),
            "Bilbo's Gambit" => assert_eq!(g.players[1].hand, vec![0]),
            _ => assert_eq!(named(&g, 0, name), 1),
        }
    }
}

#[test]
fn a_sacrifice_cost_takes_the_permanent_the_player_gives_up() {
    let d = prep(&[
        card(
            "Altar",
            "{1}",
            "Artifact",
            "Sacrifice an artifact or creature: Draw a card.",
            None,
        ),
        creature("Cub", "2", "2"),
        card("Ring", "{2}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for idx in 0..3 {
        put(&mut g, 0, idx);
    }
    let log = rebel(&mut g, "draw a card");
    g.human_main(0, false);
    assert_eq!(g.players[0].hand.len(), 1, "{:?}", log.borrow());
    let left = [named(&g, 0, "Cub"), named(&g, 0, "Ring")];
    assert_eq!(left.iter().sum::<usize>(), 1);
    assert!(picked(&log, if left[0] == 0 { "Cub" } else { "Ring" }));
}

/// The player may give up a creature a bot would keep, their commander too; a bot doesn't.
#[test]
fn a_sacrifice_cost_may_take_the_best_creature() {
    let d = prep(&[
        card("Altar", "{1}", "Artifact", "Sacrifice a creature: Draw a card.", None),
        creature("Titan", "9", "9"),
    ]);
    for (commander, person) in [(false, true), (true, true), (false, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let altar = put(&mut g, 0, 0);
        let titan = put(&mut g, 0, 1);
        if commander {
            let i = g.idx(titan).unwrap();
            g.perms[i].commander = 1;
        }
        if person {
            let log = rebel(&mut g, "draw a card");
            g.human_main(0, false);
            assert_eq!(named(&g, 0, "Titan"), 0, "{commander}: {:?}", log.borrow());
        } else {
            let i = g.idx(altar).unwrap();
            assert!(g.activation_plan(0, i, 0).is_none(), "a bot keeps its Titan");
        }
    }
}

#[test]
fn target_player_controls_is_the_player_the_human_names() {
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Purge",
            "{B}",
            "Sorcery",
            "Destroy all creatures target player controls.",
            None,
        ),
    ]);
    let d1 = prep(&[creature("Cub", "2", "2")]);
    let mut g = game(&[&d0, &d1, &d1]);
    put(&mut g, 0, 0);
    put(&mut g, 1, 0);
    put(&mut g, 2, 0);
    g.players[0].hand = vec![1];
    let log = rebel(&mut g, "Cast Purge");
    g.human_main(0, false);
    let left = [named(&g, 1, "Cub"), named(&g, 2, "Cub")];
    assert_eq!(left.iter().sum::<usize>(), 1, "{:?}", log.borrow());
    assert!(picked(&log, if left[0] == 0 { "P1" } else { "P2" }));
}

// ------------------------------------------------------------ more choices that were made
// for the player at the table

#[test]
fn the_player_is_asked_before_their_protection_spell_is_cast() {
    let db = db();
    for yes in [true, false] {
        let d0 = prep(&[
            Card::basic_land("Forest", 'G'),
            db.get("Snakeskin Veil").unwrap().clone(),
            creature("Cub", "2", "2"),
        ]);
        let d1 = prep(&[
            Card::basic_land("Swamp", 'B'),
            card("Murder", "{B}", "Instant", "Destroy target creature.", None),
        ]);
        let mut g = game(&[&d0, &d1]);
        put(&mut g, 0, 0);
        put(&mut g, 0, 2);
        put(&mut g, 1, 0);
        g.players[0].hand = vec![1];
        g.players[1].hand = vec![1];
        g.active = 1;
        let asks = human(&mut g, move |ask, _| match ask {
            Ask::YesNo { prompt, suggested } => {
                assert!(
                    prompt.contains("Protect it with Snakeskin Veil"),
                    "{}",
                    prompt
                );
                assert!(
                    prompt.contains("Murder") && prompt.contains("Cub"),
                    "{}",
                    prompt
                );
                // (A 2/2 isn't worth the card to the bot.)
                assert!(!*suggested);
                Answer::Yes(yes)
            }
            Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
        assert_eq!(
            asks.borrow()
                .iter()
                .filter(|a| matches!(a, Ask::YesNo { .. }))
                .count(),
            1
        );
        assert_eq!(
            named(&g, 0, "Cub"),
            yes as usize,
            "saved only if the player says so"
        );
        assert_eq!(g.players[0].hand.len(), !yes as usize);
    }
}

#[test]
fn a_hexproof_player_is_not_offered_as_a_target() {
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Drain",
            "{B}",
            "Sorcery",
            "Target opponent loses 3 life.",
            None,
        ),
    ]);
    let d1 = prep(&[card(
        "Barricade",
        "{1}",
        "Artifact",
        "You have hexproof.",
        None,
    )]);
    let mut g = game(&[&d0, &d1, &d1, &d1]);
    put(&mut g, 0, 0);
    put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    let seen: Log = Default::default();
    let s2 = seen.clone();
    let done = Cell::new(false);
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::AutoTap(find(actions, "Cast Drain").unwrap())
        }
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("opponent") => {
            s2.borrow_mut().extend(options.iter().cloned());
            Answer::Pick(vec![option(options, "P3")])
        }
        _ => Answer::Pass,
    });
    let life = g.players[3].life;
    g.human_main(0, false);
    assert_eq!(seen.borrow().len(), 2, "{:?}", seen.borrow());
    assert!(!picked(&seen, "P1"), "the hexproof player can't be named");
    assert_eq!(g.players[3].life, life - 3);
}

#[test]
fn call_damage_control_returns_cards_of_two_different_kinds() {
    let db = db();
    // (first pick, what the second pick offers)
    for (first, second) in [
        ("Ring", vec!["Cub", "Golem"]),
        ("Golem", vec!["Ring", "Cub", "Orb"]),
    ] {
        let d = prep(&[
            Card::basic_land("Forest", 'G'),
            db.get("Call Damage Control").unwrap().clone(),
            card("Ring", "{2}", "Artifact", "", None),
            creature("Cub", "2", "2"),
            card("Orb", "{4}", "Artifact", "", None),
            card(
                "Golem",
                "{3}",
                "Artifact Creature — Golem",
                "",
                Some(("3", "3")),
            ),
        ]);
        let mut g = game(&[&d, &d]);
        put(&mut g, 0, 0);
        put(&mut g, 0, 0);
        g.players[0].hand = vec![1];
        g.players[0].graveyard = vec![2, 3, 4, 5];
        let (done, n) = (Cell::new(false), Cell::new(0));
        let then = second[0];
        human(&mut g, move |ask, _| match ask {
            Ask::Act { actions, .. } if !done.replace(true) => {
                Answer::AutoTap(find(actions, "Cast Call Damage Control").unwrap())
            }
            Ask::Pick {
                prompt, options, ..
            } if prompt.contains("Return which card") => {
                n.set(n.get() + 1);
                if n.get() == 1 {
                    Answer::Pick(vec![option(options, first)])
                } else {
                    // An artifact card took the artifact mode: no second artifact. An
                    // artifact creature card leaves either mode for the other card.
                    assert_eq!(options, &second, "after {}", first);
                    Answer::Pick(vec![option(options, second[0])])
                }
            }
            Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        g.human_main(0, false);
        let hand: Vec<String> = g.players[0]
            .hand
            .iter()
            .map(|&c| name_of(&g, 0, c))
            .collect();
        assert_eq!(hand, vec![first.to_string(), then.to_string()]);
    }
}

#[test]
fn an_aura_returned_to_the_battlefield_goes_where_the_player_says() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Rebirth",
            "{W}",
            "Sorcery",
            "Return target enchantment card from your graveyard to the battlefield.",
            None,
        ),
        card(
            "Mantle",
            "{1}{W}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature gets +2/+2.",
            None,
        ),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let cub = put(&mut g, 0, 3);
    put(&mut g, 0, 4);
    g.players[0].hand = vec![1];
    g.players[0].graveyard = vec![2];
    let done = Cell::new(false);
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::AutoTap(find(actions, "Cast Rebirth").unwrap())
        }
        Ask::Pick {
            prompt,
            options,
            suggested,
            ..
        } if prompt.contains("enchant which") => {
            assert!(options[suggested[0]].contains("Kodiak"));
            Answer::Pick(vec![option(options, "Cub")])
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    let aura = g.perms.iter().find(|x| x.is(T_AURA)).expect("the Aura");
    assert_eq!(aura.attached, Some(cub));
}

#[test]
fn the_player_chooses_the_crew() {
    let d = prep(&[
        card(
            "Car",
            "{2}",
            "Artifact — Vehicle",
            "Crew 2",
            Some(("5", "5")),
        ),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let car = put(&mut g, 0, 0);
    let cub = put(&mut g, 0, 1);
    let kodiak = put(&mut g, 0, 2);
    let done = Cell::new(false);
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::Pick(vec![find(actions, "Crew Car").unwrap()])
        }
        Ask::Pick {
            prompt,
            options,
            suggested,
            ..
        } if prompt.contains("Crew") => {
            assert!(options[suggested[0]].contains("Cub"), "the small one");
            Answer::Pick(vec![option(options, "Kodiak")])
        }
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert!(perm(&g, car).crewed);
    assert!(perm(&g, kodiak).tapped && !perm(&g, cub).tapped);
}

#[test]
fn the_player_says_which_creature_attacks_tomiks_planeswalker() {
    let db = db();
    let d0 = prep(&[creature("Cub", "2", "2"), creature("Kodiak", "4", "4")]);
    let d1 = prep(&[
        db.get("Tomik, Orzhov Lawmage").unwrap().clone(),
        db.get("Chandra, Flameshaper").unwrap().clone(),
    ]);
    let mut g = game(&[&d0, &d1]);
    let cub = put(&mut g, 0, 0);
    let kodiak = put(&mut g, 0, 1);
    let tomik = put(&mut g, 1, 0);
    let i = g.idx(tomik).unwrap();
    g.perms[i].tapped = true;
    let walker = put(&mut g, 1, 1);
    let i = g.idx(walker).unwrap();
    g.perms[i].loyalty = 9;
    let asked = Rc::new(Cell::new(false));
    let a2 = asked.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Attack { defenders, .. } => {
            let w = option(defenders, "planeswalker");
            Answer::Attacks(vec![(cub, w), (kodiak, w)])
        }
        Ask::Pick {
            prompt,
            options,
            suggested,
            ..
        } if prompt.contains("Only one creature can attack") => {
            a2.set(true);
            assert!(options[suggested[0]].contains("Cub"), "the first declared");
            Answer::Pick(vec![option(options, "Kodiak")])
        }
        _ => Answer::Pass,
    });
    g.active = 0;
    g.combat(0);
    assert!(asked.get());
    assert!(perm(&g, kodiak).tapped && !perm(&g, cub).tapped);
    assert_eq!(perm(&g, walker).loyalty, 5);
}

#[test]
fn the_player_picks_the_lands_an_effect_untaps() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Glade", "", "Land", "{T}: Add {G}.", None),
        card("Grove", "", "Land", "{T}: Add {G}.", None),
        card("Wake", "{G}", "Sorcery", "Untap up to two lands.", None),
    ]);
    let mut g = game(&[&d, &d]);
    let forest = put(&mut g, 0, 0);
    for idx in [1, 2] {
        let id = put(&mut g, 0, idx);
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
    }
    g.players[0].hand = vec![3];
    let log = rebel(&mut g, "Cast Wake");
    g.human_main(0, false);
    // The bot would untap the first two tapped lands (the Forest that paid, a Glade).
    assert!(picked(&log, "Grove"), "{:?}", log.borrow());
    let untapped: Vec<String> = g
        .perms
        .iter()
        .filter(|x| !x.tapped)
        .map(|x| g.perm_name(x))
        .collect();
    assert_eq!(untapped, vec!["Grove".to_string()]);
    assert!(perm(&g, forest).tapped);
}

#[test]
fn klaw_lets_the_player_choose_among_the_revealed_cards() {
    let db = db();
    let d0 = prep(&[
        db.get("Klaw, Sonic Subjugator").unwrap().clone(),
        creature("Cub", "2", "2"),
    ]);
    let d1 = prep(&[
        card("Ring", "{2}", "Artifact", "", None),
        card("Charm", "{1}{U}", "Instant", "Draw a card.", None),
        card("Orb", "{4}", "Artifact", "", None),
    ]);
    // The player's Klaw: they choose one of the two cards shown.
    let mut g = game(&[&d0, &d1]);
    g.players[0].graveyard = vec![1];
    g.players[1].hand = vec![0, 1, 2];
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("hand") => {
            assert_eq!(options.len(), 2, "two cards revealed: {:?}", options);
            contrary(ask, &l2)
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::YesNo { .. } => Answer::Yes(true),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    let gy = g.players[1].graveyard.clone();
    assert_eq!(gy.len(), 1, "{:?}", log.borrow());
    assert!(picked(&log, &name_of(&g, 1, gy[0])));
    // A bot's Klaw: the player chooses the card they show.
    let mut g = game(&[&d1, &d0]);
    g.players[0].hand = vec![0, 1, 2];
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick { prompt, .. } if prompt.contains("Reveal 1 card") => contrary(ask, &l2),
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        _ => Answer::Pass,
    });
    put(&mut g, 1, 0);
    let gy = g.players[0].graveyard.clone();
    assert_eq!(gy.len(), 1, "{:?}", log.borrow());
    assert!(picked(&log, &name_of(&g, 0, gy[0])));
}

#[test]
fn cloak_and_dagger_take_the_card_or_the_creature_the_player_says() {
    let db = db();
    let d0 = prep(&[db.get("Cloak and Dagger, Entwined").unwrap().clone()]);
    let d1 = prep(&[
        creature("Kodiak", "4", "4"),
        card("Ring", "{2}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 1, 0);
    g.players[1].hand = vec![1];
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick { prompt, .. } if prompt.contains("the card or a creature") => contrary(ask, &l2),
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::YesNo { .. } => Answer::Yes(true),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    assert_eq!(log.borrow().len(), 1, "asked once");
    // The bot takes the creature; the player took the card.
    assert!(picked(&log, "Ring"), "{:?}", log.borrow());
    assert_eq!(named(&g, 1, "Kodiak"), 1);
    assert!(g.players[1].hand.is_empty());
}

#[test]
fn the_player_says_whose_graveyard_is_exiled() {
    let db = db();
    let d0 = prep(&[db.get("Angel of Finality").unwrap().clone()]);
    let d1 = prep(&[
        creature("Cub", "2", "2"),
        card("Ring", "{2}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d0, &d1, &d1]);
    g.players[1].graveyard = vec![0, 0];
    g.players[2].graveyard = vec![1];
    let log = rebel(&mut g, "");
    put(&mut g, 0, 0);
    // The bot exiles the one with the creature cards.
    assert!(picked(&log, "P2's graveyard"), "{:?}", log.borrow());
    assert_eq!(g.players[1].graveyard.len(), 2);
    assert!(g.players[2].graveyard.is_empty());
}

#[test]
fn a_token_copy_is_of_the_creature_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Self-Reflection").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    for _ in 0..6 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    g.players[0].hand = vec![1];
    let log = rebel(&mut g, "Cast Self-Reflection");
    g.human_main(0, false);
    assert!(picked(&log, "Cub"), "{:?}", log.borrow());
    let cubs = g.perms.iter().filter(|x| g.perm_name(x).contains("Cub"));
    assert_eq!(cubs.count(), 2, "the Cub and its copy");
}

#[test]
fn a_permanent_becomes_a_copy_of_the_creature_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Hall of Echoes").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..5 {
        put(&mut g, 0, 0);
    }
    let hall = put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    let log = rebel(&mut g, "becomes a copy");
    g.human_main(0, false);
    assert!(picked(&log, "Cub"), "{:?}", log.borrow());
    assert_eq!(perm(&g, hall).p, 2, "a Cub, not the Kodiak");
}

#[test]
fn the_player_picks_the_spell_cast_for_free() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Windfall of Time",
            "{U}",
            "Sorcery",
            "You may cast a spell with mana value 4 or less from your hand without paying its mana cost.",
            None,
        ),
        creature("Cub", "2", "2"),
        card(
            "Giant",
            "{3}{G}",
            "Creature — Giant",
            "Trample",
            Some(("7", "7")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1, 2, 3];
    let log = rebel(&mut g, "Cast Windfall of Time");
    g.human_main(0, false);
    assert!(picked(&log, "Cub"), "{:?}", log.borrow());
    assert_eq!((named(&g, 0, "Cub"), named(&g, 0, "Giant")), (1, 0));
}

#[test]
fn a_keyword_may_go_to_a_creature_that_has_it() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Wings",
            "{W}",
            "Instant",
            "Target creature gains flying until end of turn.",
            None,
        ),
        creature("Cub", "2", "2"),
        card("Bird", "{W}", "Creature — Bird", "Flying", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    g.players[0].hand = vec![1];
    let seen: Log = Default::default();
    let s2 = seen.clone();
    let done = Cell::new(false);
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } if !done.replace(true) => {
            Answer::AutoTap(find(actions, "Cast Wings").unwrap())
        }
        Ask::Pick { options, .. } => {
            s2.borrow_mut().extend(options.iter().cloned());
            Answer::Pick(vec![option(options, "Bird")])
        }
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    // (The bot only looks at the creatures that lack it.)
    assert!(
        picked(&seen, "Bird") && picked(&seen, "Cub"),
        "{:?}",
        seen.borrow()
    );
    assert!(g.players[0].hand.is_empty());
}

#[test]
fn counters_come_off_the_permanent_the_player_targets() {
    let d0 = prep(&[card(
        "Thief",
        "{1}{B}",
        "Creature — Rogue",
        "When this creature enters, remove up to two counters from target permanent.",
        Some(("1", "1")),
    )]);
    let d1 = prep(&[creature("Cub", "2", "2"), creature("Kodiak", "4", "4")]);
    let mut g = game(&[&d0, &d1]);
    let cub = put(&mut g, 1, 0);
    let kodiak = put(&mut g, 1, 1);
    for id in [cub, kodiak] {
        let i = g.idx(id).unwrap();
        g.perms[i].counters = 2;
    }
    g.recalc();
    let log = rebel(&mut g, "");
    put(&mut g, 0, 0);
    assert!(picked(&log, "Cub"), "{:?}", log.borrow());
    assert_eq!((perm(&g, cub).counters, perm(&g, kodiak).counters), (0, 2));
}

#[test]
fn herbie_puts_down_the_land_the_player_picks() {
    let db = db();
    let d = prep(&[
        db.get("H.E.R.B.I.E. Scout Unit").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        card("Tower", "", "Land", "{T}: Add {C}.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![1, 2];
    let log = rebel(&mut g, "");
    put(&mut g, 0, 0);
    // (The bot puts down the last of the lands that make the most colours: the Tower.)
    assert!(picked(&log, "Forest"), "{:?}", log.borrow());
    assert_eq!((named(&g, 0, "Tower"), named(&g, 0, "Forest")), (0, 1));
}

#[test]
fn the_player_picks_the_land_that_returns_from_the_graveyard() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Tower", "", "Land", "{T}: Add {C}.", None),
        card(
            "Regrow",
            "{G}",
            "Sorcery",
            "Return target land card from your graveyard to the battlefield.",
            None,
        ),
        card("Oasis", "", "Land", "{T}: Add {G} or {U}.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[0].hand = vec![2];
    g.players[0].graveyard = vec![1, 3];
    let log = rebel(&mut g, "Cast Regrow");
    g.human_main(0, false);
    assert!(picked(&log, "Tower"), "{:?}", log.borrow());
    assert_eq!((named(&g, 0, "Tower"), named(&g, 0, "Oasis")), (1, 0));
}

#[test]
fn an_additional_cost_sacrifices_the_creature_the_player_picks() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Eaten Alive").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let d1 = prep(&[creature("Giant", "7", "7")]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    let log = rebel(&mut g, "Cast Eaten Alive");
    g.human_main(0, false);
    assert!(picked(&log, "Kodiak"), "{:?}", log.borrow());
    assert_eq!(named(&g, 0, "Kodiak"), 0);
    // ("Exile target creature or planeswalker": their own Cub, the pick the bot wouldn't make.)
    assert!(picked(&log, "Cub"), "{:?}", log.borrow());
    assert_eq!((named(&g, 0, "Cub"), named(&g, 1, "Giant")), (0, 1));
}

#[test]
fn graft_surgeons_counters_go_where_the_player_says() {
    let db = db();
    let d = prep(&[
        db.get("Graft Surgeon").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    let surgeon = put(&mut g, 0, 0);
    let cub = put(&mut g, 0, 1);
    let kodiak = put(&mut g, 0, 2);
    let log = rebel(&mut g, "");
    let i = g.idx(surgeon).unwrap();
    g.destroy(i);
    g.run_pending();
    assert!(picked(&log, "Cub"), "{:?}", log.borrow());
    assert_eq!((perm(&g, cub).counters, perm(&g, kodiak).counters), (1, 0));
}

#[test]
fn the_player_picks_the_card_that_stays_on_top() {
    let d = prep(&[
        card(
            "Plunderer",
            "{2}{B}",
            "Creature — Pirate",
            "When this creature enters, look at the top three cards of your library. You may put one of those cards back on top of your library. Put the rest into your graveyard.",
            Some(("2", "2")),
        ),
        card("Ring", "{2}", "Artifact", "", None),
        creature("Cub", "2", "2"),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![0, 0, 1, 2, 3].into();
    let log = rebel(&mut g, "");
    put(&mut g, 0, 0);
    let lib = g.players[0].library.clone();
    assert_eq!(lib.len(), 3, "{:?}", log.borrow());
    assert_eq!(g.players[0].graveyard.len(), 2);
    assert!(picked(&log, &name_of(&g, 0, lib[2])));
}

#[test]
fn the_player_takes_the_revealed_card_they_want() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Summons",
            "{G}",
            "Sorcery",
            "Look at the top four cards of your library. You may put a creature card from among them onto the battlefield. Put the rest on the bottom of your library in any order.",
            None,
        ),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1];
    g.players[0].library = vec![0, 0, 0, 2, 3, 0].into();
    let log = rebel(&mut g, "Cast Summons");
    g.human_main(0, false);
    assert!(picked(&log, "Cub"), "{:?}", log.borrow());
    assert_eq!((named(&g, 0, "Cub"), named(&g, 0, "Kodiak")), (1, 0));
}

#[test]
fn thor_exiles_the_graveyard_card_the_player_picks() {
    let db = db();
    let d = prep(&[
        db.get("Thor, God of Thunder").unwrap().clone(),
        card("Charm", "{1}{U}", "Instant", "Draw a card.", None),
        card(
            "Bolt",
            "{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].graveyard = vec![1, 2];
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick { prompt, .. } if prompt.contains("from your graveyard") => contrary(ask, &l2),
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    let ex = g.players[0].exile.clone();
    assert_eq!(ex.len(), 1, "{:?}", log.borrow());
    assert!(picked(&log, &name_of(&g, 0, ex[0])));
    assert_eq!(g.players[0].playable.len(), 1);
}

#[test]
fn the_player_names_the_opponent_an_effect_helps() {
    let db = db();
    // The Sentry's token, Gleaming Splendor's other card, Wishclaw Talisman's new owner.
    for (name, what) in [
        ("The Sentry, Golden Guardian", ""),
        ("Gleaming Splendor", "each draw a card"),
        ("Wishclaw Talisman", "search your library"),
    ] {
        let d0 = prep(&[
            db.get(name).unwrap().clone(),
            Card::basic_land("Plains", 'W'),
        ]);
        let d1 = prep(&[creature("Cub", "2", "2")]);
        let mut g = game(&[&d0, &d1, &d1]);
        g.active = 0;
        for _ in 0..3 {
            put(&mut g, 0, 1);
        }
        let hands = [g.players[1].hand.len(), g.players[2].hand.len()];
        let log: Log = Default::default();
        let (l2, done) = (log.clone(), Cell::new(false));
        human(&mut g, move |ask, _| match ask {
            Ask::Act { actions, .. } => match find(actions, what) {
                Some(k) if !what.is_empty() && !done.replace(true) => Answer::AutoTap(k),
                _ => Answer::Pass,
            },
            Ask::Pick { prompt, .. } if prompt.contains("Which o") => contrary(ask, &l2),
            Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        put(&mut g, 0, 0);
        if !what.is_empty() {
            g.human_main(0, false);
        }
        assert_eq!(log.borrow().len(), 1, "{}: asked once", name);
        let o = if picked(&log, "P1") { 1 } else { 2 };
        match name {
            "The Sentry, Golden Guardian" => {
                assert!(g.perms.iter().any(|x| x.ctrl as usize == o && x.is_token()))
            }
            "Gleaming Splendor" => {
                assert_eq!(g.players[o].hand.len(), hands[o - 1] + 1)
            }
            _ => assert_eq!(named(&g, o, name), 1),
        }
    }
}

/// The human at seat 0 takes action `act` once (none when empty) and, at each question
/// whose prompt contains `at`, picks the option containing `want` (the suggestion at every
/// other question). The prompts seen are noted in the log.
fn wants(g: &mut Game, act: &'static str, at: &'static str, want: &'static str) -> Log {
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, act) {
            Some(k) if !act.is_empty() && !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick {
            prompt,
            options,
            suggested,
            ..
        } => {
            l2.borrow_mut().push(prompt.clone());
            if prompt.contains(at) {
                Answer::Pick(vec![option(options, want)])
            } else {
                Answer::Pick(suggested.clone())
            }
        }
        Ask::YesNo { suggested, .. } => Answer::Yes(*suggested),
        Ask::Number { suggested, .. } => Answer::Num(*suggested),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    log
}

fn dragon(name: &str) -> Card {
    card(
        name,
        "{1}{R}",
        "Creature — Dragon",
        "Flying",
        Some(("4", "4")),
    )
}

#[test]
fn the_black_arrow_hits_what_the_player_aims_at() {
    let db = db();
    for (want, cub_damage, dragons) in [("Cub", 1, 1), ("Smaug", 0, 0)] {
        let d = prep(&[
            db.get("The Black Arrow").unwrap().clone(),
            creature("Cub", "2", "2"),
            dragon("Smaug"),
        ]);
        let mut g = game(&[&d, &d]);
        let cub = put(&mut g, 1, 1);
        put(&mut g, 1, 2);
        let log = wants(&mut g, "", "damage - choose the target", want);
        put(&mut g, 0, 0);
        assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
        assert_eq!(perm(&g, cub).damage, cub_damage);
        assert_eq!(named(&g, 1, "Smaug"), dragons, "a Dragon it hits dies");
    }
}

#[test]
fn the_eagles_return_the_creature_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("The Eagles Are Coming!").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    g.players[0].hand = vec![1];
    let log = wants(&mut g, "Cast The Eagles", "Return which creature", "Kodiak");
    g.human_main(0, false);
    assert_eq!(
        (named(&g, 0, "Cub"), named(&g, 0, "Kodiak")),
        (1, 0),
        "{:?}",
        log.borrow()
    );
    assert_eq!(name_of(&g, 0, g.players[0].hand[0]), "Kodiak");
}

#[test]
fn the_player_keeps_the_permanents_they_choose_from_liliana() {
    let db = db();
    let d = prep(&[
        db.get("Liliana, Dreadhorde General").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    let lili = put(&mut g, 1, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    let log = wants(&mut g, "", "Keep which creature", "Cub");
    fire(&mut g, lili, "of each permanent type");
    assert_eq!(log.borrow().len(), 1, "one land: no question for it");
    assert_eq!(
        (
            named(&g, 0, "Cub"),
            named(&g, 0, "Kodiak"),
            named(&g, 0, "Forest")
        ),
        (1, 0, 1)
    );
}

#[test]
fn super_adaptoid_copies_the_creature_the_player_names() {
    let db = db();
    let d = prep(&[
        db.get("Super-Adaptoid").unwrap().clone(),
        card(
            "Flyer",
            "{1}{U}",
            "Creature — Bird",
            "Flying",
            Some(("1", "1")),
        ),
        card(
            "Brute",
            "{1}{R}",
            "Creature — Ogre",
            "Trample, haste",
            Some(("3", "3")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 1);
    put(&mut g, 1, 2);
    let log = wants(&mut g, "", "Copy the keywords", "Flyer");
    let robot = put(&mut g, 0, 0);
    let kw = perm(&g, robot).kw;
    assert_eq!(
        (kw & FLYING != 0, kw & TRAMPLE != 0),
        (true, false),
        "{:?}",
        log.borrow()
    );
}

#[test]
fn restricted_mana_casts_the_spell_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Desolation of Smaug").unwrap().clone(),
        dragon("Whelp"),
        card(
            "Wyrm",
            "{2}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    // (The four mana pay generic costs only: two more Mountains for the red.)
    for _ in 0..6 {
        put(&mut g, 0, 0);
    }
    g.players[0].hand = vec![1, 2, 3];
    let log = wants(&mut g, "Cast Desolation", "with this mana", "Whelp");
    g.human_main(0, false);
    assert_eq!(
        (named(&g, 0, "Whelp"), named(&g, 0, "Wyrm")),
        (1, 0),
        "{:?}",
        log.borrow()
    );
}

#[test]
fn night_nurse_returns_the_card_the_player_picks() {
    let db = db();
    let d = prep(&[
        db.get("Night Nurse, Healer of Heroes").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].graveyard = vec![1, 2];
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| contrary(ask, &l2));
    put(&mut g, 0, 0);
    assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
    assert_eq!(g.players[0].hand.len(), 1);
    assert!(picked(&log, &name_of(&g, 0, g.players[0].hand[0])));
}

#[test]
fn shuri_copies_the_artifacts_the_player_names() {
    let db = db();
    let robot =
        |name: &str, n: &str| card(name, "{2}", "Artifact Creature — Robot", "", Some((n, n)));
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Shuri, Wakandan Inventor").unwrap().clone(),
        robot("Mk1", "1"),
        robot("Mk3", "3"),
        robot("Mk6", "6"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let ids = [put(&mut g, 0, 2), put(&mut g, 0, 3), put(&mut g, 0, 4)];
    // The bot would turn its Mk1 into a Mk6; the player makes the Mk6 a Mk3.
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "becomes a copy") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick {
            prompt, options, ..
        } => {
            l2.borrow_mut().push(prompt.clone());
            let want = if prompt.contains("Which artifact becomes") {
                "Mk6"
            } else {
                "Mk3"
            };
            Answer::Pick(vec![option(options, want)])
        }
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    let p: Vec<i16> = ids.iter().map(|&id| perm(&g, id).p).collect();
    assert_eq!(p, vec![1, 3, 3], "{:?}", log.borrow());
}

#[test]
fn the_player_says_which_opponent_gets_another_poison_counter() {
    let db = db();
    let d = prep(&[
        db.get("Powerful Broker").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[1].poison = 1;
    g.players[2].poison = 3;
    let log = rebel(&mut g, "another counter");
    g.human_main(0, false);
    assert!(picked(&log, "P1"), "{:?}", log.borrow());
    assert_eq!((g.players[1].poison, g.players[2].poison), (2, 3));
}

#[test]
fn the_player_picks_both_permanents_a_flicker_takes() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Gone Fishing",
            "{U}",
            "Instant",
            "Exile two target creatures and/or lands you control, then return them to the battlefield under their owner's control.",
            None,
        ),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
        creature("Moose", "5", "5"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let ids = [put(&mut g, 0, 2), put(&mut g, 0, 3), put(&mut g, 0, 4)];
    g.players[0].hand = vec![1];
    let log: Log = Default::default();
    let (l2, done, n) = (log.clone(), Cell::new(false), Cell::new(0));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "Cast Gone Fishing") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("Exile and return") => {
            l2.borrow_mut().push(prompt.clone());
            n.set(n.get() + 1);
            let want = if n.get() == 1 { "Moose" } else { "Cub" };
            Answer::Pick(vec![option(options, want)])
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert_eq!(log.borrow().len(), 2, "{:?}", log.borrow());
    let there: Vec<bool> = ids.iter().map(|&id| g.idx(id).is_some()).collect();
    assert_eq!(there, vec![false, true, false], "new objects: new ids");
    assert_eq!(g.own_creatures(0, None).len(), 3);
}

#[test]
fn a_spell_prepares_the_creature_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Lesson Plan",
            "{U}",
            "Sorcery",
            "Up to one creature you control becomes prepared.",
            None,
        ),
        db.get("Stingerquill Voxmancer").unwrap().clone(),
        db.get("Woodwork Prodigy").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let ids = [put(&mut g, 0, 2), put(&mut g, 0, 3)];
    g.players[0].hand = vec![1];
    let log = wants(&mut g, "Cast Lesson Plan", "becomes prepared", "Woodwork");
    g.human_main(0, false);
    let prepared: Vec<bool> = ids.iter().map(|&id| perm(&g, id).prepared).collect();
    assert_eq!(prepared, vec![false, true], "{:?}", log.borrow());
}

#[test]
fn face_yourself_copies_the_creatures_of_the_player_named() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Face Yourself").unwrap().clone(),
    ]);
    let d1 = prep(&[creature("Cub", "2", "2")]);
    let d2 = prep(&[creature("Kodiak", "4", "4")]);
    let mut g = game(&[&d0, &d1, &d2]);
    g.active = 0;
    for _ in 0..7 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 1, 0);
    put(&mut g, 2, 0);
    g.players[0].hand = vec![1];
    let log = wants(&mut g, "Cast Face Yourself", "of which player", "P1");
    g.human_main(0, false);
    assert_eq!(
        (named(&g, 0, "Cub token"), named(&g, 0, "Kodiak token")),
        (1, 0),
        "{:?}",
        log.borrow()
    );
}

#[test]
fn the_player_names_both_permanents_of_an_exchange() {
    let d0 = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Burglar's Plot",
            "{U}",
            "Sorcery",
            "Exchange control of two target nonland permanents that share a card type.",
            None,
        ),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let d1 = prep(&[creature("Moose", "5", "5"), creature("Giant", "7", "7")]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    put(&mut g, 1, 0);
    put(&mut g, 1, 1);
    g.players[0].hand = vec![1];
    // The bot would give its Cub for the Giant.
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "Cast Burglar") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("xchange") => {
            l2.borrow_mut().push(prompt.clone());
            let want = if prompt.contains("which permanent first") {
                "Kodiak"
            } else {
                "Moose"
            };
            Answer::Pick(vec![option(options, want)])
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert_eq!(log.borrow().len(), 2, "{:?}", log.borrow());
    assert_eq!((named(&g, 0, "Cub"), named(&g, 0, "Moose")), (1, 1));
    assert_eq!((named(&g, 1, "Kodiak"), named(&g, 1, "Giant")), (1, 1));
}

#[test]
fn the_player_chooses_which_exiled_card_they_may_play() {
    let d = prep(&[
        card(
            "Raider",
            "{2}{R}{R}",
            "Creature — Orc Pirate",
            "When this creature enters, exile the top two cards of your library. Choose one of them. Until the end of your next turn, you may play that card.",
            Some(("5", "2")),
        ),
        creature("Cub", "2", "2"),
        card(
            "Giant",
            "{3}{G}",
            "Creature — Giant",
            "Trample",
            Some(("7", "7")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![0, 0, 1, 2].into();
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| contrary(ask, &l2));
    put(&mut g, 0, 0);
    assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
    let can: Vec<String> = g.players[0]
        .playable
        .iter()
        .map(|x| g.card(x.card).name.clone())
        .collect();
    assert_eq!(can.len(), 1);
    assert!(picked(&log, &can[0]));
}

#[test]
fn i_am_iron_man_goes_on_the_creature_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("I Am Iron Man").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "3", "3"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..3 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 0, 2);
    let kodiak = put(&mut g, 0, 3);
    g.players[0].hand = vec![1];
    let log = wants(
        &mut g,
        "Cast I Am Iron Man",
        "Which creature becomes",
        "Kodiak",
    );
    g.human_main(0, false);
    let x = perm(&g, kodiak);
    assert_eq!(
        (x.p, x.temp_kw & FLYING != 0),
        (4, true),
        "{:?}",
        log.borrow()
    );
}

#[test]
fn sorcerous_spyglass_names_the_card_the_player_picks() {
    let db = db();
    let d0 = prep(&[db.get("Sorcerous Spyglass").unwrap().clone()]);
    let d1 = prep(&[
        card("Wand", "{2}", "Artifact", "{T}: Draw a card.", None),
        card(
            "Staff",
            "{3}",
            "Artifact",
            "{2}, {T}: Staff deals 2 damage to any target.",
            None,
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 1, 0);
    put(&mut g, 1, 1);
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| contrary(ask, &l2));
    let glass = put(&mut g, 0, 0);
    assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
    let name = g.card(perm(&g, glass).named.unwrap()).name.clone();
    assert!(picked(&log, &name), "{} / {:?}", name, log.borrow());
}

#[test]
fn the_player_chooses_to_sacrifice_or_to_pay_an_additional_cost() {
    let db = db();
    for sacrifice in [false, true] {
        let d0 = prep(&[
            Card::basic_land("Swamp", 'B'),
            db.get("Eaten Alive").unwrap().clone(),
            creature("Cub", "2", "2"),
        ]);
        let d1 = prep(&[creature("Giant", "7", "7")]);
        let mut g = game(&[&d0, &d1]);
        g.active = 0;
        for _ in 0..5 {
            put(&mut g, 0, 0);
        }
        put(&mut g, 0, 2);
        put(&mut g, 1, 0);
        g.players[0].hand = vec![1];
        let asked: Log = Default::default();
        let (a2, done) = (asked.clone(), Cell::new(false));
        human(&mut g, move |ask, _| match ask {
            Ask::Act { actions, .. } => match find(actions, "Cast Eaten Alive") {
                Some(k) if !done.replace(true) => Answer::AutoTap(k),
                _ => Answer::Pass,
            },
            Ask::YesNo { prompt, .. } => {
                a2.borrow_mut().push(prompt.clone());
                Answer::Yes(sacrifice)
            }
            Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        g.human_main(0, false);
        assert!(
            picked(&asked, "rather than pay {3}{B}"),
            "{:?}",
            asked.borrow()
        );
        assert_eq!(named(&g, 1, "Giant"), 0, "cast either way");
        let tapped = g.perms.iter().filter(|x| x.tapped).count();
        assert_eq!(
            (named(&g, 0, "Cub"), tapped),
            if sacrifice { (0, 1) } else { (1, 5) }
        );
    }
}

#[test]
fn a_soft_counter_asks_the_player_whether_they_pay() {
    // (A bot holds such a counter while the caster could pay, so the question is asked
    // here directly.)
    for (lands, pay, line) in [
        (3, false, "P0 doesn't pay {3}"),
        (3, true, "P0 pays {3}"),
        (2, true, "P0 can't pay {3}"),
    ] {
        let d = prep(&[Card::basic_land("Forest", 'G')]);
        let mut g = game(&[&d, &d]);
        for _ in 0..lands {
            put(&mut g, 0, 0);
        }
        let asked: Log = Default::default();
        let a2 = asked.clone();
        human(&mut g, move |ask, _| match ask {
            Ask::YesNo { prompt, .. } => {
                a2.borrow_mut().push(prompt.clone());
                Answer::Yes(pay)
            }
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        let paid = g.pay_soft_counter(0, 1, "Icy Reception", "Bear", 3);
        assert_eq!(paid, pay && lands == 3);
        assert_eq!(asked.borrow().len(), usize::from(lands == 3), "{}", line);
        let tapped = g.perms.iter().filter(|x| x.tapped).count();
        assert_eq!(tapped, if paid { 3 } else { 0 });
        let log = g.log.as_ref().unwrap();
        assert!(log.iter().any(|l| l.contains(line)), "{:?}", log);
    }
}

#[test]
fn the_player_sacrifices_or_discards_for_bullseyes_cost() {
    let db = db();
    let d = prep(&[
        db.get("Bullseye, Death Dealer").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
        card("Trinket", "{1}", "Artifact", "", None),
        card("Charm", "{1}{U}", "Instant", "Draw a card.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    for _ in 0..3 {
        put(&mut g, 0, 1);
    }
    put(&mut g, 0, 2);
    g.players[0].hand = vec![3];
    let life = g.players[1].life;
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "sacrifice an artifact or discard") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick { prompt, .. } if prompt.contains("Pay the cost how") => contrary(ask, &l2),
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::YesNo { suggested, .. } => Answer::Yes(*suggested),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
    let discarded = picked(&log, "Discard Charm");
    assert_eq!(
        (g.players[0].hand.len(), named(&g, 0, "Trinket")),
        if discarded { (0, 1) } else { (1, 0) },
        "{:?}",
        log.borrow()
    );
    assert!(g.players[1].life < life || g.perms.iter().any(|x| x.damage > 0));
}

#[test]
fn the_player_picks_the_legendary_card_a_cost_discards() {
    let db = db();
    let legend = |name: &str| {
        card(
            name,
            "{1}{G}",
            "Legendary Creature — Bear",
            "",
            Some(("2", "2")),
        )
    };
    let d = prep(&[
        db.get("Solitary Cell").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        legend("Baloo"),
        legend("Yogi"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    g.players[0].hand = vec![2, 3];
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "discard a legendary card") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick { prompt, .. } if prompt.contains("Discard which card") => contrary(ask, &l2),
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
    let gy = g.players[0].graveyard.clone();
    assert_eq!(gy.len(), 1);
    assert!(picked(&log, &name_of(&g, 0, gy[0])));
}

/// The numbers the human at seat 0 answers, in order (the suggestion after that); the
/// prompts are noted.
fn numbers(g: &mut Game, answers: &'static [i32]) -> Log {
    let log: Log = Default::default();
    let (l2, k) = (log.clone(), Cell::new(0));
    human(g, move |ask, _| match ask {
        Ask::Number {
            prompt, suggested, ..
        } => {
            l2.borrow_mut().push(prompt.clone());
            k.set(k.get() + 1);
            Answer::Num(*answers.get(k.get() - 1).unwrap_or(suggested))
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        _ => Answer::Pass,
    });
    log
}

#[test]
fn the_player_divides_combat_damage_among_blockers() {
    let d = prep(&[
        creature("Moose", "5", "5"),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    let moose = put(&mut g, 0, 0);
    let (cub, kodiak) = (put(&mut g, 1, 1), put(&mut g, 1, 2));
    // Nothing to the blocker the bot would kill first: all five to the other.
    let log = numbers(&mut g, &[0]);
    let attacks = [Attack {
        attacker: moose,
        def: Def::Player(1),
        blockers: vec![cub, kodiak],
        blocked: true,
    }];
    g.damage_step(0, &attacks, false);
    assert_eq!(log.borrow().len(), 1, "the last blocker takes the rest");
    let spared = if log.borrow()[0].contains("Cub") {
        (cub, kodiak)
    } else {
        (kodiak, cub)
    };
    assert_eq!(g.idx(spared.0).map(|i| g.perms[i].damage), Some(0));
    assert!(g.idx(spared.1).is_none_or(|i| g.perms[i].damage == 5));
}

#[test]
fn the_player_may_keep_trample_damage_on_the_blocker() {
    let d = prep(&[
        card(
            "Giant",
            "{3}{G}",
            "Creature — Giant",
            "Trample",
            Some(("7", "7")),
        ),
        creature("Cub", "2", "2"),
    ]);
    for (answer, through) in [(7, 0), (2, 5), (1, 0)] {
        let mut g = game(&[&d, &d]);
        let giant = put(&mut g, 0, 0);
        let cub = put(&mut g, 1, 1);
        let life = g.players[1].life;
        let log = numbers(
            &mut g,
            if answer == 7 {
                &[7]
            } else if answer == 2 {
                &[2]
            } else {
                &[1]
            },
        );
        let attacks = [Attack {
            attacker: giant,
            def: Def::Player(1),
            blockers: vec![cub],
            blocked: true,
        }];
        g.damage_step(0, &attacks, false);
        assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
        assert_eq!(life - g.players[1].life, through, "{} to the Cub", answer);
    }
}

/// Trample with deathtouch at the table (CR 702.19b, 702.2c): 1 is lethal, so the player
/// may send 6 of 7 over a 4/4; or keep more on the blocker; less than 1 tramples nothing.
#[test]
fn the_player_tramples_over_with_deathtouch_after_one_damage() {
    let d = prep(&[
        card(
            "Adaptoid",
            "{3}{G}",
            "Creature — Construct",
            "Deathtouch, trample",
            Some(("7", "7")),
        ),
        creature("Kodiak", "4", "4"),
    ]);
    for (answer, through) in [(1, 6), (3, 4), (0, 0)] {
        let mut g = game(&[&d, &d]);
        let x = put(&mut g, 0, 0);
        let k = put(&mut g, 1, 1);
        let life = g.players[1].life;
        let log = numbers(
            &mut g,
            match answer {
                1 => &[1],
                3 => &[3],
                _ => &[0],
            },
        );
        let attacks = [Attack {
            attacker: x,
            def: Def::Player(1),
            blockers: vec![k],
            blocked: true,
        }];
        g.damage_step(0, &attacks, false);
        assert!(log.borrow()[0].contains("1 is lethal"), "{:?}", log.borrow());
        assert_eq!(life - g.players[1].life, through, "{} to the Kodiak", answer);
    }
}

#[test]
fn the_player_targets_their_own_cant_block_effect_in_combat() {
    let d0 = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Stumble",
            "{R}",
            "Instant",
            "Target creature can't block this turn.",
            None,
        ),
        creature("Moose", "5", "5"),
    ]);
    let d1 = prep(&[creature("Cub", "2", "2"), creature("Kodiak", "6", "6")]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    put(&mut g, 0, 0);
    let moose = put(&mut g, 0, 2);
    let ids = [put(&mut g, 1, 0), put(&mut g, 1, 1)];
    g.players[0].hand = vec![1];
    g.players[1].life = 5;
    g.in_combat = true;
    g.ext.attack_def = vec![(moose, 1)];
    let i = g.idx(moose).unwrap();
    g.perms[i].attacking = true;
    let bot = ai::net_target(&g, 0).map(|x| x.0);
    assert!(bot.is_some(), "the bot would aim it by itself");
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| contrary(ask, &l2));
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let stopped: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|&id| perm(&g, id).temp_kw & CANT_BLOCK != 0)
        .collect();
    assert_eq!(stopped.len(), 1, "{:?}", log.borrow());
    assert_ne!(Some(stopped[0]), bot, "{:?}", log.borrow());
}

#[test]
fn mister_hyde_takes_the_counter_from_the_creature_the_player_names() {
    let db = db();
    let d = prep(&[
        db.get("Mister Hyde, Monster Within").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let hyde = put(&mut g, 0, 0);
    let ids = [put(&mut g, 0, 1), put(&mut g, 0, 2)];
    for id in ids {
        let i = g.idx(id).unwrap();
        g.perms[i].counters = 1;
    }
    g.recalc();
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("Remove a counter from which") => {
            l2.borrow_mut().push(prompt.clone());
            Answer::Pick(vec![option(options, "Kodiak")])
        }
        Ask::Pick {
            options, suggested, ..
        } => match options.iter().position(|o| o.contains("emove a counter")) {
            Some(k) => Answer::Pick(vec![k]),
            None => Answer::Pick(suggested.clone()),
        },
        Ask::YesNo { .. } => Answer::Yes(true),
        _ => Answer::Pass,
    });
    fire(&mut g, hyde, "upkeep");
    assert_eq!(log.borrow().len(), 1, "{:?}", g.log);
    let counters: Vec<i16> = ids.iter().map(|&id| perm(&g, id).counters).collect();
    assert_eq!(counters, vec![1, 0]);
    assert_eq!(g.players[0].hand.len(), 1);
}

#[test]
fn the_player_takes_the_card_they_want_from_the_top_of_the_library() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Rally",
            "{G}",
            "Sorcery",
            "Look at the top four cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            None,
        ),
        creature("Cub", "2", "2"),
        card(
            "Giant",
            "{3}{G}",
            "Creature — Giant",
            "Trample",
            Some(("7", "7")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1];
    g.players[0].library = vec![0, 0, 0, 2, 3, 0].into();
    let log = rebel(&mut g, "Cast Rally");
    g.human_main(0, false);
    assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
    assert_eq!(g.players[0].hand.len(), 1);
    assert!(picked(&log, &name_of(&g, 0, g.players[0].hand[0])));
    assert_eq!(g.players[0].library.len(), 5);
}

#[test]
fn photon_blast_barrage_hits_what_the_player_aims_each_copy_at() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Photon Blast Barrage").unwrap().clone(),
    ]);
    let d1 = prep(&[creature("Cub", "2", "2"), creature("Kodiak", "4", "4")]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    for _ in 0..3 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 1, 0);
    let kodiak = put(&mut g, 1, 1);
    g.players[0].hand = vec![1];
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "Cast Photon") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Number { .. } => Answer::Num(1),
        Ask::Pick {
            prompt, options, ..
        } => {
            l2.borrow_mut().push(prompt.clone());
            Answer::Pick(vec![option(options, "Kodiak")])
        }
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert_eq!(perm(&g, kodiak).damage, 2, "{:?} {:?}", log.borrow(), g.log);
    assert_eq!(named(&g, 1, "Cub"), 1);
}

#[test]
fn the_player_taps_the_creatures_they_choose_for_teamwork() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Repulsor Blast").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let d1 = prep(&[creature("Giant", "7", "7")]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    for _ in 0..4 {
        put(&mut g, 0, 0);
    }
    let ids = [put(&mut g, 0, 2), put(&mut g, 0, 3)];
    put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    let life = g.players[1].life;
    let log = wants(&mut g, "with teamwork", "Teamwork: tap which", "Kodiak");
    g.human_main(0, false);
    let tapped: Vec<bool> = ids.iter().map(|&id| perm(&g, id).tapped).collect();
    assert_eq!(tapped, vec![false, true], "{:?}", log.borrow());
    assert_eq!(life - g.players[1].life, 2, "cast with teamwork");
}

#[test]
fn the_player_taps_the_artifacts_they_choose_for_a_cost() {
    let db = db();
    let trinket = |name: &str| card(name, "{1}", "Artifact", "", None);
    let d = prep(&[
        db.get("Tenured Tethermage").unwrap().clone(),
        trinket("Alpha"),
        trinket("Beta"),
        trinket("Gamma"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let mage = put(&mut g, 0, 0);
    let ids = [put(&mut g, 0, 1), put(&mut g, 0, 2), put(&mut g, 0, 3)];
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "tap two untapped artifacts") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("for the cost") => {
            l2.borrow_mut().push(prompt.clone());
            Answer::Pick(vec![option(options, "Beta"), option(options, "Gamma")])
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::YesNo { suggested, .. } => Answer::Yes(*suggested),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    let tapped: Vec<bool> = ids.iter().map(|&id| perm(&g, id).tapped).collect();
    assert_eq!(tapped, vec![false, true, true], "{:?}", log.borrow());
    assert_eq!(perm(&g, mage).counters, 2);
}

#[test]
fn the_player_picks_the_graveyard_card_a_cost_exiles() {
    let db = db();
    let d = prep(&[
        db.get("Gallia, Tragic Host").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..5 {
        put(&mut g, 0, 1);
    }
    g.players[0].graveyard = vec![0, 2, 3];
    let log: Log = Default::default();
    let (l2, done) = (log.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "exile another creature card") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick { prompt, .. } if prompt.contains("for the cost") => contrary(ask, &l2),
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    assert_eq!(log.borrow().len(), 1, "{:?}", log.borrow());
    assert_eq!(named(&g, 0, "Gallia, Tragic Host"), 1);
    let ex = g.players[0].exile.clone();
    assert_eq!(ex.len(), 1);
    assert!(picked(&log, &name_of(&g, 0, ex[0])));
}

#[test]
fn etalis_free_spells_are_the_ones_the_player_wants() {
    let db = db();
    let d0 = prep(&[
        db.get("Etali, Primal Storm").unwrap().clone(),
        creature("Cub", "2", "2"),
    ]);
    let d1 = prep(&[creature("Kodiak", "4", "4")]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let etali = put(&mut g, 0, 0);
    g.players[0].library = vec![1, 1].into();
    g.players[1].library = vec![0, 0].into();
    let log: Log = Default::default();
    let l2 = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick {
            prompt, options, ..
        } if prompt.contains("without paying") => {
            l2.borrow_mut().push(prompt.clone());
            Answer::Pick(vec![option(options, "Kodiak")])
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        _ => Answer::Pass,
    });
    fire(&mut g, etali, "attacks");
    assert_eq!(log.borrow().len(), 1, "{:?}", g.log);
    assert_eq!(
        (named(&g, 0, "Kodiak"), named(&g, 0, "Cub")),
        (1, 0),
        "the bot casts both"
    );
}

#[test]
fn uldaros_copies_the_graveyard_cards_the_player_picks() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Island", 'U'),
        db.get("Uldaros Theorix").unwrap().clone(),
        creature("Cub", "2", "2"),
        card("Ring", "{2}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..5 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 0, 1);
    g.players[0].hand = vec![2];
    g.players[0].graveyard = vec![3, 4];
    let log = wants(&mut g, "Cast Uldaros", "Copy which cards", "Ring");
    g.human_main(0, false);
    assert!(picked(&log, "Copy which cards"), "{:?}", log.borrow());
    let copies = |what: &str| {
        g.perms
            .iter()
            .filter(|x| g.perm_name(x).contains(what))
            .count()
    };
    assert_eq!(
        (copies("Ring"), copies("Cub")),
        (1, 0),
        "the bot takes both: {:?}",
        g.log
    );
    assert_eq!(g.players[0].graveyard, vec![3]);
}

/// Design step S4c: the human gets priority in every step where they could act - an
/// opponent's upkeep, beginning of combat and so on - and not when they have nothing at
/// instant speed (`may_respond`).
#[test]
fn the_human_gets_priority_in_each_step_they_could_act() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bolt", "{G}", "Instant", "Bolt deals 2 damage to any target.", None),
        card("Growth", "{G}", "Sorcery", "Put a +1/+1 counter on target creature.", None),
    ]);
    let phases = |hand: u16| {
        let mut g = game(&[&d, &d]);
        put(&mut g, 0, 0);
        g.players[0].hand = vec![hand];
        let asks = human(&mut g, |_, _| Answer::Pass);
        g.take_turn(1, false);
        let seen: Vec<String> = asks
            .borrow()
            .iter()
            .filter_map(|a| match a {
                Ask::Act { phase, .. } => Some(phase.clone()),
                _ => None,
            })
            .collect();
        seen
    };
    let with_bolt = phases(1);
    for step in ["Upkeep (P1's turn)", "Draw step (P1's turn)", "Precombat main phase (P1's turn)"] {
        assert!(with_bolt.iter().any(|p| p == step), "{step} in {with_bolt:?}");
    }
    let with_sorcery = phases(2);
    assert!(
        !with_sorcery.iter().any(|p| p.contains("P1's turn)")),
        "nothing to do at instant speed: {with_sorcery:?}"
    );
}

#[test]
fn the_player_picks_the_attacker_a_sneak_cost_returns() {
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card("Ninja", "{4}{B}", "Creature — Human Ninja", "Sneak {B}", Some(("3", "3"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Giant", "{4}{R}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let d1 = prep(&[card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 2);
    let giant = put(&mut g, 0, 3);
    for id in [bear, giant] {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
        g.perms[i].attacking = true;
        g.ext.attack_def.push((id, 1));
    }
    g.ext.unblocked = vec![(bear, Def::Player(1)), (giant, Def::Player(1))];
    g.players[0].hand = vec![1];
    g.in_combat = true;
    g.enter_step(super::priority::Step::DeclareBlockers);
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { options, suggested, .. } => {
            // The bot's rule returns the Bear (least power); the player returns the Giant.
            assert!(options[suggested[0]].contains("Bear"));
            Answer::Pick(vec![options.iter().position(|o| o.contains("Giant")).unwrap()])
        }
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    let opts = CastOpts { sneak: true, ..Default::default() };
    assert!(g.cast(0, Src::Hand(0), opts), "the Ninja is cast for its sneak cost");
    assert!(asks.borrow().iter().any(|a| matches!(a, Ask::Pick { .. })), "the player was asked");
    assert!(g.idx(giant).is_none(), "the Giant went back to hand");
    assert!(g.idx(bear).is_some(), "the Bear still attacks");
    assert!(g.players[0].hand.contains(&3));
}

/// An Aura coming back from exile without being cast: the player picks among exactly the
/// hosts it can legally enchant (CR 303.4f). Not targeting, so hexproof creatures count;
/// before, with no legal pick of the targeting kind, the player wasn't asked.
#[test]
fn an_aura_returning_from_exile_asks_the_player_for_its_host() {
    let d0 = prep(&[card("Curse", "{1}{B}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets -1/-1.", None)]);
    let d1 = prep(&[card("Elf", "{G}", "Creature — Elf", "Hexproof", Some(("2", "2")))]);
    let mut g = game(&[&d0, &d1]);
    let (_e1, e2) = (put(&mut g, 1, 0), put(&mut g, 1, 0));
    g.players[0].exile = vec![0];
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { .. } => Answer::Pick(vec![1]),
        _ => Answer::Pass,
    });
    let i = g.return_from_exile(0, 0, 0).expect("it enters");
    let n = asks
        .borrow()
        .iter()
        .filter(|a| matches!(a, Ask::Pick { options, .. } if options.len() == 2))
        .count();
    assert_eq!(n, 1, "{:?}", asks.borrow());
    assert_eq!(g.perms[i].attached, Some(e2));
}

/// Casting an "enchant creature you control" Aura, the player is offered only their own
/// creatures (as the spell's target legality reads it).
#[test]
fn an_aura_of_your_own_creature_offers_only_your_creatures() {
    let d0 = prep(&[card("Pact", "{1}{W}", "Enchantment — Aura", "Enchant creature you control\nEnchanted creature gets +1/+1.", None)]);
    let d1 = prep(&[card("Elf", "{G}", "Creature — Elf", "", Some(("2", "2")))]);
    let mut g = game(&[&d0, &d1]);
    let theirs = put(&mut g, 1, 0);
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { .. } => Answer::Pick(vec![0]),
        _ => Answer::Pass,
    });
    let pick = g.h_aura_target(0, (0, 0));
    assert!(pick.is_none_or(|i| g.perms[i].id != theirs), "{:?}", asks.borrow());
    assert!(asks.borrow().iter().all(|a| !matches!(a, Ask::Pick { .. })), "nothing of theirs offered: {:?}", asks.borrow());
}

#[test]
fn a_replay_with_some_answers_shows_the_next_question_only() {
    // The browser's Play tab replays the game from the start after every answer
    // (`ReplayIo`): the GUI must see exactly what a live game would show next.
    let db = db();
    let setup = test_setup(&db, 24);
    let io = Rc::new(ScriptIo::new(Vec::new()));
    let (_, answers, _) = play_with(&setup, &db, Box::new(SharedIo(io.clone())));
    let asks = io.asks.borrow().clone();
    let log = io.log.borrow().clone();
    let log_at = io.log_at.borrow().clone();
    assert!(asks.len() > 20);
    for k in [0, 1, 7, asks.len() / 2, asks.len() - 1] {
        let (tx, rx) = std::sync::mpsc::channel();
        let r = ReplayIo {
            queue: RefCell::new(answers[..k].iter().cloned().map(ToEngine::Answer).collect()),
            out: tx,
            asked: Cell::new(false),
        };
        play_with(&setup, &db, Box::new(r));
        let got: Vec<FromEngine> = rx.try_iter().filter(|m| !matches!(m, FromEngine::Step { .. })).collect();
        assert_eq!(got.len(), 1, "one message after {} answers", k);
        let FromEngine::Ask { ask, view, .. } = &got[0] else {
            panic!("a question after {} answers", k)
        };
        assert_eq!(format!("{:?}", ask), format!("{:?}", asks[k]));
        let from = if k == 0 { 0 } else { log_at[k - 1] };
        assert_eq!(view.new_log, log[from..log_at[k]].to_vec());
    }
}

#[test]
fn a_replay_ending_in_a_dump_request_shows_only_the_dump() {
    // "Report bug" sends a dump request while a question is open: the replay must answer
    // with the dump and not go on to auto-answer that question.
    let db = db();
    let setup = test_setup(&db, 29);
    let io = Rc::new(ScriptIo::new(Vec::new()));
    let (_, answers, _) = play_with(&setup, &db, Box::new(SharedIo(io.clone())));
    for k in [0, 5, answers.len() / 2] {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut queue: std::collections::VecDeque<ToEngine> =
            answers[..k].iter().cloned().map(ToEngine::Answer).collect();
        queue.push_back(ToEngine::Dump);
        let r = ReplayIo {
            queue: RefCell::new(queue),
            out: tx,
            asked: Cell::new(false),
        };
        play_with(&setup, &db, Box::new(r));
        let got: Vec<FromEngine> = rx.try_iter().filter(|m| !matches!(m, FromEngine::Step { .. })).collect();
        assert_eq!(got.len(), 1, "only the dump after {} answers", k);
        let FromEngine::Dump { answers: used, .. } = &got[0] else {
            panic!("a dump after {} answers", k)
        };
        assert_eq!(used.len(), k);
    }
}

/// Sanctum Lurker's '"[+2]: This planeswalker deals 1 damage ..."' belongs to the Jace token
/// it empowers (and any other planeswalker), so the table lists it on the token, by id (the
/// token has no card), and not on the creature. Choosing it resolves the Lurker's ability
/// with the token paying the loyalty. (Before, the table offered it as "Sanctum Lurker:
/// [+2]", and abilities were found by card name, so the card-less token's own were never
/// on it.)
#[test]
fn a_jace_token_has_the_loyalty_ability_sanctum_lurker_grants() {
    let db = db();
    let d = prep(&[
        db.get("Sanctum Lurker").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let seen: Rc<RefCell<Vec<ActOption>>> = Default::default();
    let s2 = seen.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => {
            let first = s2.borrow().is_empty();
            if first {
                s2.borrow_mut().extend(actions.iter().cloned());
                if let Some(k) = actions.iter().position(|a| a.label.starts_with("Jace: [+2]")) {
                    return Answer::Pick(vec![k]);
                }
            }
            Answer::Pass
        }
        Ask::YesNo { .. } => Answer::Yes(true),
        _ => Answer::Pass,
    });
    let lurker = put(&mut g, 0, 0);
    let jace = g
        .perms
        .iter()
        .find(|x| x.tok == Tok::Jace)
        .map(|x| x.id)
        .expect("empower Jace 1 makes a Jace token");
    let ji = g.idx(jace).unwrap();
    assert!(g.perms[ji].is(T_PLANESWALKER) && g.perms[ji].loyalty == 1);
    let (life0, life1) = (g.players[0].life, g.players[1].life);
    g.human_main(0, false);
    let acts = seen.borrow();
    let labels: Vec<&str> = acts.iter().map(|a| a.label.as_str()).collect();
    let plus = acts
        .iter()
        .find(|a| a.label.starts_with("Jace: [+2]"))
        .unwrap_or_else(|| panic!("the token offers the [+2]: {:?}", labels));
    assert_eq!(plus.perm, Some(jace), "found on the table by the token's id");
    assert!(
        acts.iter().any(|a| a.label.starts_with("Jace: [-1]") && a.perm == Some(jace)),
        "and its own [-1]: {:?}",
        labels
    );
    assert!(
        !labels.iter().any(|l| l.starts_with("Sanctum Lurker: [+2]")),
        "the creature doesn't have it: {:?}",
        labels
    );
    let ji = g.idx(jace).unwrap();
    assert_eq!(g.perms[ji].loyalty, 3, "the token paid +2");
    assert_eq!(g.players[1].life, life1 - 1, "the Lurker's ability resolved");
    assert_eq!(g.players[0].life, life0 + 1);
    assert!(g.idx(lurker).is_some());
}

/// A bot (no host named) activates the granted [+2] through the creature; the Jace token
/// pays and the Lurker's ability resolves. With two planeswalkers, a named host pays.
#[test]
fn a_granted_loyalty_ability_resolves_with_a_jace_token_paying() {
    let db = db();
    let d = prep(&[
        db.get("Sanctum Lurker").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let lurker = put(&mut g, 0, 0);
    let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).unwrap().id;
    let li = g.idx(lurker).unwrap();
    let k = g
        .activatable(&g.perms[li])
        .find(|(_, a)| a.trig == Trig::Loyalty(2))
        .map(|(k, _)| k)
        .unwrap();
    let life1 = g.players[1].life;
    assert!(g.activate(0, lurker, k));
    assert_eq!(g.players[1].life, life1 - 1);
    let ji = g.idx(jace).unwrap();
    assert_eq!(g.perms[ji].loyalty, 3);
    // Once per turn per planeswalker: the token has used its loyalty activation.
    assert!(g.activation_plan(0, ji, 0).is_none(), "its [-1] waits for next turn");
    assert!(!g.activate(0, lurker, k), "no other planeswalker can pay");
    assert_eq!(g.players[1].life, life1 - 1);
}

/// Jace's Machinations: this turn the Jace token's loyalty abilities, its own and the one
/// Sanctum Lurker grants, are actions in an instant-speed window too; without it they wait
/// for a main phase.
#[test]
fn jaces_machinations_offers_the_tokens_loyalty_abilities_at_instant_speed() {
    let db = db();
    let d = prep(&[
        db.get("Sanctum Lurker").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    for machinations in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 1;
        g.ext.turn_no = 4;
        let seen: Rc<RefCell<Vec<String>>> = Default::default();
        let s2 = seen.clone();
        human(&mut g, move |ask, _| {
            if let Ask::Act { actions, .. } = ask {
                s2.borrow_mut().extend(actions.iter().map(|a| a.label.clone()));
            }
            Answer::Pass
        });
        put(&mut g, 0, 0);
        if machinations {
            g.players[0].px.jace_instant = g.ext.turn_no;
        }
        g.human_window(0, "a window", |_| {});
        let labels = seen.borrow();
        for l in ["Jace: [-1]", "Jace: [+2]"] {
            assert_eq!(labels.iter().any(|s| s.starts_with(l)), machinations, "{} {:?}", l, labels);
        }
    }
}

/// A Jace token's "[-1]: Surveil 1" waits on the stack while something above it asks the
/// player a question: the table names it after the token. (The stack view looked the
/// ability's card up, and a card-less token's is none: the Play tab crashed, in 13 of 200
/// human-seat games of a Jace-heavy list.)
#[test]
fn a_jace_tokens_ability_on_the_stack_is_named_after_the_token() {
    let db = db();
    let d = prep(&[
        db.get("Sanctum Lurker").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    human(&mut g, |_, _| Answer::Pass);
    put(&mut g, 0, 0);
    let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).unwrap().id;
    g.stack.push(StackItem {
        id: 1,
        ctrl: 0,
        kind: StackKind::Ability(Pending {
            ctrl: 0,
            source: Some(jace),
            card: (0, NO_CARD),
            back: false,
            ability: 0,
            snapshot: None,
            subject: None,
            teamwork: false,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x: None,
            cast: false,
            that_player: None,
            reflexive: false,
        }),
    });
    let v = g.view();
    assert_eq!(v.stack.len(), 1);
    assert_eq!(v.stack[0].name, "Jace");
    assert!(v.stack[0].ability);
}
#[test]
fn an_unpayable_may_pay_says_so() {
    // Lich's Relic entering with no mana open (The Mind Stone's end-step blink): the
    // question says the {2} can't be paid, and the bot's suggestion is no.
    let db = db();
    let cards: Vec<Card> = ["Lich's Relic", "Swamp", "Vampire Nighthawk"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    let d = prep(&cards);
    for open in [0, 2] {
        let mut g = game(&[&d, &d, &d, &d]);
        for _ in 0..open {
            put(&mut g, 0, 1);
        }
        let foes: Vec<u32> = (1..4).map(|p| put(&mut g, p, 2)).collect();
        let asks = human(&mut g, |ask, _| match ask {
            Ask::YesNo { .. } => Answer::Yes(true),
            _ => Answer::Auto,
        });
        put(&mut g, 0, 0);
        let asks = asks.borrow();
        let Some(Ask::YesNo { prompt, suggested }) =
            asks.iter().find(|a| matches!(a, Ask::YesNo { .. }))
        else {
            panic!("asked whether to pay");
        };
        let alive = foes.iter().filter(|f| g.idx(**f).is_some()).count();
        if open == 0 {
            assert!(prompt.contains("can't pay {2} now"), "{prompt}");
            assert!(!suggested, "the bot says no");
            assert_eq!(alive, 3, "nothing paid, nothing destroyed");
        } else {
            assert!(prompt.ends_with("pay the cost?"), "{prompt}");
            assert!(suggested, "worth {{2}}: one creature of each opponent");
            let picks = asks.iter().filter(|a| matches!(a, Ask::Pick { .. })).count();
            assert_eq!(picks, 3, "a target chosen for each opponent");
            assert_eq!(alive, 0, "each opponent's creature destroyed");
        }
    }
}

/// Deep hint's fair fork: the game is the same up to the fork, the fork is repeatable from
/// its seed, and it re-deals the opponents' hidden cards (the play-out differs from the plain
/// fork on the same seed). `hint_playouts` plays every option once per play-out.
#[test]
fn a_fair_fork_replays_to_the_fork_and_hint_playouts_count() {
    use super::review::{hint_options, hint_playouts};
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    let db = db();
    let setup = test_setup(&db, 24);
    let io = Rc::new(ScriptIo::new(Vec::new()));
    let (_, answers, _) = play_with(&setup, &db, Box::new(SharedIo(io.clone())));
    let log = io.log.borrow().clone();
    let at = io.log_at.borrow().clone();
    assert!(answers.len() > 12);
    // At the fork itself: the seat keeps its own hand, the opponents' hands are re-dealt.
    let hands = |dump: &str| -> Vec<String> {
        dump.lines().filter(|l| l.trim_start().starts_with("hand:")).map(String::from).collect()
    };
    let at_fork = |k: usize, fair: bool| {
        let io = Rc::new(ScriptIo {
            answers: RefCell::new(answers[..k].to_vec().into()),
            stop_when_done: true,
            ..Default::default()
        });
        let shared = SharedIo(io.clone());
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            play_forked_with(&setup, &db, Box::new(shared), Some((k, 77)), fair);
        }));
        let d = io.dump.borrow().clone().expect("a dump at the fork");
        hands(&d)
    };
    // (A question in the middle of another action is asked before the fork is made: the first
    // one from a third of the game on that isn't.)
    let k = (answers.len() / 3..answers.len() / 2)
        .find(|&k| at_fork(k, true) != at_fork(k, false))
        .expect("a fork at a question");
    let fork = |fair: bool| {
        let io = Rc::new(ScriptIo::new(answers[..k].to_vec()));
        play_forked_with(&setup, &db, Box::new(SharedIo(io.clone())), Some((k, 77)), fair);
        let l = io.log.borrow().clone();
        l
    };
    let (a, b, plain) = (fork(true), fork(true), fork(false));
    assert_eq!(a, b, "a fair fork is repeatable from its seed");
    assert_eq!(a[..at[k]], log[..at[k]], "the game is unchanged up to the fork");
    assert_ne!(a, plain, "the fair fork re-deals the opponents' hands");
    let short = Report {
        note: String::new(),
        setup: setup.clone(),
        answers: answers[..k].to_vec(),
    };
    let before = hands(&replay(&short, &db).dump.expect("a dump at k"));
    let (fair_h, plain_h) = (at_fork(k, true), at_fork(k, false));
    assert_eq!(before.len(), 4);
    assert_eq!(fair_h[setup.seat], before[setup.seat], "the seat keeps its own hand");
    assert_eq!(plain_h, before, "a plain fork re-deals no hand");
    assert!(
        (0..4).any(|p| p != setup.seat && fair_h[p] != before[p]),
        "a fair fork re-deals the opponents' hands"
    );
    // Hint play-outs at question k: every option on each play-out's luck.
    let report = Report {
        note: String::new(),
        setup: setup.clone(),
        answers: answers[..k].to_vec(),
    };
    let probe = replay(&report, &db);
    let opts = hint_options(&probe.asks[k]);
    assert!(!opts.is_empty());
    assert!(opts.last().unwrap().0.starts_with("the bot's choice"));
    let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
    let (wins, played) = hint_playouts(&report, &db, &opts, 0..3, None, &done, &cancel);
    assert_eq!(played, 3);
    assert_eq!(done.into_inner(), 3 * opts.len());
    assert!(wins.iter().all(|&w| w <= 3));
    // Cancelled: nothing runs.
    let stop = AtomicBool::new(true);
    let (_, none) = hint_playouts(&report, &db, &opts, 0..3, None, &AtomicUsize::new(0), &stop);
    assert_eq!(none, 0);
}

/// Tougher opponents (`PlayOptions::tougher_bots`): playing the game again takes every
/// look-ahead choice from `Setup::looked`, makes no new one, and is the same game; the human
/// seat never looks ahead. The browser and the deep hint play the game again all the time.
#[test]
fn tougher_opponents_keep_their_choices_when_the_game_is_played_again() {
    let db = db();
    let mut setup = test_setup(&db, 24);
    setup.opts.tougher_bots = true;
    let io = Rc::new(ScriptIo::new(Vec::new()));
    let (_, answers, _) = play_with(&setup, &db, Box::new(SharedIo(io.clone())));
    let (asks, log) = (io.asks.borrow().clone(), io.log.borrow().clone());
    let looks: Vec<&String> = log.iter().filter(|l| l.contains(" looks ahead: ")).collect();
    assert!(!looks.is_empty() && looks.iter().all(|l| !l.contains("AI P0 looks")), "{looks:?}");
    let made: Vec<(u64, u8)> = setup.looked.clone().into();
    assert!(made.iter().any(|x| x.1 > 0));
    // A saved report carries the choices, and plays the same game with them.
    let report = Report { note: String::new(), setup: setup.clone(), answers: answers.clone() };
    let back = parse_report(&report_text(&report, None, "", &log)).expect("reads back");
    assert_eq!(Vec::from(back.setup.looked.clone()), made);
    assert_eq!(replay(&back, &db).log, log);
    assert_eq!(Vec::from(back.setup.looked), made, "nothing new was looked at");
    // As the browser does it: after some answers, the same next question, and the rest of
    // the turn (not shown) is played without looking ahead.
    let k = asks.len() / 2;
    let (tx, rx) = std::sync::mpsc::channel();
    let r = ReplayIo {
        queue: RefCell::new(answers[..k].iter().cloned().map(ToEngine::Answer).collect()),
        out: tx,
        asked: Cell::new(false),
    };
    play_with(&setup, &db, Box::new(r));
    let got: Vec<FromEngine> = rx.try_iter().filter(|m| !matches!(m, FromEngine::Step { .. })).collect();
    let [FromEngine::Ask { ask, .. }] = &got[..] else { panic!("one question") };
    assert_eq!(format!("{ask:?}"), format!("{:?}", asks[k]));
    assert_eq!(Vec::from(setup.looked.clone()), made);
    // Without the choices they are made again, alike.
    setup.looked = Default::default();
    let fresh = Report { setup: setup.clone(), ..report };
    assert_eq!(replay(&fresh, &db).log, log);
    assert_eq!(Vec::from(setup.looked), made);
}

/// Options saved before `tougher_bots` existed still load.
#[test]
fn old_play_options_load() {
    let old = r#"{"stop_on_bot_spells":true,"step_bot_turns":false,"show_bot_hands":false,"stop_every_window":false,"auto_mana":true}"#;
    let o: PlayOptions = serde_json::from_str(old).expect("loads");
    assert!(o.stop_on_bot_spells && o.auto_mana && !o.tougher_bots);
}

/// A fork never changes its own question: when bots' turns lie between the last answer and
/// question k, they go as they went.
#[test]
fn a_fork_leaves_its_question_alone() {
    let db = db();
    let setup = test_setup(&db, 24);
    let io = Rc::new(ScriptIo::new(Vec::new()));
    let (_, answers, _) = play_with(&setup, &db, Box::new(SharedIo(io.clone())));
    let (log, at) = (io.log.borrow().clone(), io.log_at.borrow().clone());
    // The questions with a draw between the last answer and them.
    let later: Vec<usize> = (1..answers.len())
        .filter(|&k| log[at[k - 1]..at[k]].iter().any(|l| l.contains(" draws ")))
        .collect();
    assert!(later.len() > 10, "{later:?}");
    let changed: Vec<usize> = later
        .iter()
        .copied()
        .filter(|&k| {
            let io = Rc::new(ScriptIo {
                answers: RefCell::new(answers[..k].to_vec().into()),
                stop_when_done: true,
                ..Default::default()
            });
            let shared = SharedIo(io.clone());
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                play_forked_with(&setup, &db, Box::new(shared), Some((k, 77)), true);
            }));
            io.log.borrow()[..] != log[..at[k]]
        })
        .collect();
    assert!(changed.is_empty(), "changed: {changed:?} of {later:?}");
}

/// A hint for "counter this?": once the person has answered, the other seats' hands are dealt
/// again before one of them may counter the spell itself.
#[test]
fn a_fair_fork_hides_the_other_counterspells() {
    let d: &'static _ = Box::leak(Box::new(prep(&[
        Card::basic_land("Island", 'U'),
        card("Cancel", "{U}", "Instant", "Counter target spell.", None),
        card("Drain", "{U}", "Sorcery", "Each opponent loses 9 life.", None),
    ])));
    let countered = |fork: bool| {
        let mut g = game(&[d, d, d]);
        g.active = 2;
        for p in 0..3 {
            put(&mut g, p, 0);
            g.players[p].library = vec![0; 40].into();
            g.players[p].life = 9;
        }
        g.players[0].hand = vec![1];
        g.players[1].hand = vec![1];
        g.players[2].hand = vec![2];
        human(&mut g, |ask, _| match ask {
            Ask::YesNo { .. } => Answer::Yes(false),
            _ => Answer::Auto,
        });
        if fork {
            let h = g.human.as_ref().unwrap();
            h.fork.set(Some((0, 77)));
            h.fork_fair.set(true);
        }
        assert!(g.cast(2, Src::Hand(0), CastOpts::default()));
        assert_eq!(g.players[0].hand, [1], "the person said no");
        assert_eq!(g.human.as_ref().unwrap().transcript.borrow().len(), 1);
        g.players[1].graveyard.contains(&1)
    };
    assert!(countered(false), "the next seat counters it in the real game");
    assert!(!countered(true), "a play-out deals that seat a new hand first");
}

/// `inspect_at` looks at the game at a main-phase question, before it is asked.
#[test]
fn inspect_at_sees_the_game_at_a_question() {
    let db = db();
    let setup = test_setup(&db, 29);
    let io = Rc::new(ScriptIo::new(Vec::new()));
    let (_, answers, _) = play_with(&setup, &db, Box::new(SharedIo(io.clone())));
    let report = Report {
        note: String::new(),
        setup: setup.clone(),
        answers: answers.clone(),
    };
    let asks = replay(&report, &db).asks;
    let k = (0..asks.len().min(answers.len()))
        .rev()
        .find(|&k| matches!(&asks[k], Ask::Act { window: false, .. }))
        .expect("a main phase");
    let seen: Rc<Cell<Option<(u32, usize)>>> = Rc::default();
    let s2 = seen.clone();
    let ok = inspect_at(
        &setup,
        &db,
        &answers,
        k,
        Box::new(move |g| s2.set(Some((g.round, g.perms.len())))),
    );
    assert!(ok);
    let (round, perms) = seen.get().expect("looked");
    assert!(round >= 1 && perms > 0);
}

/// "What should I play?" at a main phase of a real game: every play on the menu gets tried,
/// and shared out over workers the tries are the same.
#[test]
fn a_play_hint_tries_the_menu_of_a_real_game() {
    use crate::playtest::play_hint;
    let db = db();
    let setup = test_setup(&db, 29);
    let io = Rc::new(ScriptIo::new(Vec::new()));
    let (_, answers, _) = play_with(&setup, &db, Box::new(SharedIo(io)));
    let all = Report { note: String::new(), setup: setup.clone(), answers: answers.clone() };
    let asks = replay(&all, &db).asks;
    let k = (0..asks.len().min(answers.len()))
        .find(|&k| play_hint::plays(&asks[k]).len() >= 4)
        .expect("a main phase with two plays");
    let plays = play_hint::plays(&asks[k]);
    let report = Report { note: String::new(), setup, answers: answers[..k].to_vec() };
    let run = |idx: Vec<u32>| {
        play_hint::tries(&report, &db, &plays, play_hint::ROUNDS, idx.into_iter(), None, Default::default(), Default::default())
    };
    let t = run(vec![0, 1, 2]);
    assert_eq!(t.len(), 3);
    assert!(t.iter().all(|(_, r)| r.iter().all(|o| o.is_some())), "{plays:?} {t:?}");
    let mut shared = run(vec![0, 2]);
    shared.extend(run(vec![1]));
    shared.sort_by_key(|x| x.0);
    assert_eq!(t, shared);
    let v = play_hint::verdict(&plays, &t).unwrap();
    assert_eq!(v.chances.len(), plays.len() - 1);
    // Out of time: no hint, rather than one from half the plays.
    let late = web_time::Instant::now();
    let t = play_hint::tries(&report, &db, &plays, 1, 0..3, Some(late), Default::default(), Default::default());
    assert_eq!(play_hint::verdict(&plays, &t), None);
}

/// Brom's game: Vindictive Triumph on an opponent's Sanctum Lurker. It comes back under our
/// control until the end step, and its "planeswalkers you control have [+2]" is ours now:
/// our Jace offers the [+2], theirs doesn't (CR 613.1f, the controller's planeswalkers).
#[test]
fn a_stolen_sanctum_lurker_grants_our_jace_its_plus_two() {
    let db = db();
    let d = prep(&[
        db.get("Sanctum Lurker").unwrap().clone(),
        db.get("Vindictive Triumph").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let lurker = put(&mut g, 1, 0);
    super::tests::lands(&mut g, 0, 1, 'W');
    super::tests::lands(&mut g, 0, 2, 'B');
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "Vindictive Triumph cast");
    let log = g.log.take().unwrap();
    // (A new object, CR 400.7: the Lurker ours now, tapped.)
    assert!(g.idx(lurker).is_none(), "{log:#?}");
    assert!(
        g.perms.iter().any(|x| x.ctrl == 0 && x.is_creature() && x.tok == Tok::None),
        "back under our control: {log:#?}"
    );
    let ours = g.perms.iter().find(|x| x.tok == Tok::Jace && x.ctrl == 0).map(|x| x.id).expect("our Jace");
    let theirs = g.perms.iter().find(|x| x.tok == Tok::Jace && x.ctrl == 1).map(|x| x.id).expect("their Jace");
    let oi = g.idx(ours).unwrap();
    let ti = g.idx(theirs).unwrap();
    assert_eq!(g.granted_loyalty(&g.perms[oi]).len(), 1, "ours has the [+2]");
    assert!(g.granted_loyalty(&g.perms[ti]).is_empty(), "theirs no longer");
    let seen: Rc<RefCell<Vec<ActOption>>> = Default::default();
    let s2 = seen.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => {
            if s2.borrow().is_empty() {
                s2.borrow_mut().extend(actions.iter().cloned());
            }
            Answer::Pass
        }
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    let acts = seen.borrow();
    let labels: Vec<&str> = acts.iter().map(|a| a.label.as_str()).collect();
    assert!(
        acts.iter().any(|a| a.label.starts_with("Jace: [+2]") && a.perm == Some(ours)),
        "the table offers our Jace the [+2]: {labels:?}"
    );
}

/// The Play tab marks a mode without a legal target and doesn't take it: the bot's choice
/// stands instead (CR 700.2a).
#[test]
fn a_mode_without_a_target_is_refused() {
    let db = db();
    let d = prep(&[
        db.get("The Ruinous Wrecking Crew").unwrap().clone(),
        creature("Cub", "2", "2"),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 1);
    let seen: Log = Default::default();
    let l2 = seen.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick { options, suggested, .. } => match options.iter().position(|o| o.contains("(no legal target)")) {
            Some(k) => {
                l2.borrow_mut().push(options[k].clone());
                Answer::Pick(vec![k])
            }
            None => Answer::Pick(suggested.clone()),
        },
        Ask::YesNo { suggested, .. } => Answer::Yes(*suggested),
        _ => Answer::Pass,
    });
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    assert!(picked(&seen, "token"), "{:?} {log:#?}", seen.borrow());
    assert!(!log.iter().any(|l| l.contains("chooses: ") && l.contains("token")), "{log:#?}");
}

/// Trickster's Stratagem: the Play tab may skip the "up to one" second target, never the
/// first (CR 601.2c).
#[test]
fn only_the_up_to_target_may_be_skipped() {
    let db = db();
    let d = prep(&[
        db.get("Trickster's Stratagem").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Kodiak", "4", "4"),
        Card::basic_land("Island", 'U'),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..4 {
        put(&mut g, 0, 3);
        put(&mut g, 0, 4);
    }
    for p in [0, 1] {
        put(&mut g, p, 1);
        put(&mut g, p, 2);
    }
    g.players[0].hand = vec![0];
    let mins: Rc<RefCell<Vec<(String, usize)>>> = Default::default();
    let (m2, done) = (mins.clone(), Cell::new(false));
    human(&mut g, move |ask, _| match ask {
        Ask::Act { actions, .. } => match find(actions, "Cast Trickster") {
            Some(k) if !done.replace(true) => Answer::AutoTap(k),
            _ => Answer::Pass,
        },
        Ask::Pick { prompt, min, suggested, .. } => {
            m2.borrow_mut().push((prompt.clone(), *min));
            Answer::Pick(suggested.clone())
        }
        Ask::YesNo { suggested, .. } => Answer::Yes(*suggested),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    g.human_main(0, false);
    let mins = mins.borrow();
    assert!(mins[0].0.contains("target creature an opponent controls") && mins[0].1 == 1, "{mins:?}");
    assert!(mins[1].0.contains("connives") && mins[1].1 == 0, "{mins:?}");
}

/// Biogenic Upgrade: the player at the table splits the three counters as they cast it.
#[test]
fn biogenic_upgrade_lets_the_player_split_the_counters() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Biogenic Upgrade").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Wurm", "7", "7"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..6 {
        put(&mut g, 0, 0);
    }
    let (cub, wurm) = (put(&mut g, 0, 2), put(&mut g, 0, 3));
    g.players[0].hand = vec![1];
    human(&mut g, |ask, _| match ask {
        Ask::Pick { prompt, options, min, .. } if prompt.contains("+1/+1 counters") => {
            assert_eq!(*min, 1, "one, two, or three targets");
            Answer::Pick(vec![option(options, "Cub"), option(options, "Wurm")])
        }
        Ask::Number { prompt, min, max, .. } => {
            assert!(prompt.contains("+1/+1 counters to") && (*min, *max) == (1, 2), "{prompt}");
            Answer::Num(2)
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!((perm(&g, cub).counters, perm(&g, wurm).counters), (4, 2), "2 and 1, doubled");
}

/// Biogenic Upgrade with nothing to target but a creature whose ward the caster can't pay: the
/// player at the table may cast it (CR 702.21a), and the ward counters it.
#[test]
fn biogenic_upgrade_may_target_a_ward_too_dear() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Biogenic Upgrade").unwrap().clone(),
        beast("Sentry", "Ward {9}", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..6 {
        put(&mut g, 0, 0);
    }
    let sentry = put(&mut g, 1, 2);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    human(&mut g, |ask, _| match ask {
        Ask::Pick { options, .. } => Answer::Pick(vec![option(options, "Sentry")]),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "{:#?}", g.log);
    assert!(g.log.as_ref().unwrap().iter().any(|l| l.contains("Sentry")), "{:#?}", g.log);
    assert_eq!((perm(&g, sentry).counters, &g.players[0].graveyard[..]), (0, &[1][..]), "{:#?}", g.log);
}

/// Bolg of the North: the creature sacrificed decides the damage, dealt by a reflexive
/// trigger (CR 603.12) to the target the player names then.
#[test]
fn bolg_sacrifices_and_aims_as_the_player_says() {
    let db = db();
    let d = prep(&[
        db.get("Bolg of the North").unwrap().clone(),
        creature("Cub", "3", "3"),
        creature("Wurm", "7", "7"),
        creature("Imp", "1", "1"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let cub = put(&mut g, 0, 1);
    let (wurm, imp) = (put(&mut g, 1, 2), put(&mut g, 1, 3));
    g.log = Some(Vec::new());
    human(&mut g, |ask, _| match ask {
        Ask::Pick { options, suggested, .. } => match options.iter().position(|o| o.contains("Wurm")) {
            Some(k) => Answer::Pick(vec![k]),
            None if suggested.is_empty() => Answer::Pick(vec![0]),
            None => Answer::Pick(suggested.clone()),
        },
        Ask::YesNo { .. } => Answer::Yes(true),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    assert!(g.idx(cub).is_none(), "{log:#?}");
    assert!(log.iter().any(|l| l.contains("a reflexive trigger")), "{log:#?}");
    assert_eq!((perm(&g, wurm).damage, perm(&g, imp).damage), (3, 0), "{log:#?}");
}

/// Uldaros Theorix: the player at the table may target cards worth more than 6 mana in all,
/// but casts copies only up to that; a choice over it falls back to what fits.
#[test]
fn uldaros_casts_no_more_than_six_mana_of_copies() {
    let db = db();
    let d = prep(&[
        db.get("Uldaros Theorix").unwrap().clone(),
        card("Cub", "{4}", "Creature — Bear", "", Some(("2", "2"))),
        card("Ring", "{4}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].graveyard = vec![1, 2];
    human(&mut g, |ask, _| match ask {
        Ask::Pick { options, .. } => Answer::Pick((0..options.len()).collect()),
        Ask::YesNo { .. } => Answer::Yes(true),
        _ => Answer::Pass,
    });
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.ext.last_cast_perm = Some(g.perms[i].id);
    let source = Some(g.perms[i].id);
    let k = d.cards[0].abilities.iter().position(|a| a.text.contains("of each card type")).unwrap();
    g.pending.clear();
    g.pending.push(Pending {
        ctrl: 0,
        source,
        card: (0, 0),
        back: false,
        ability: k as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: false,
        that_player: None,
        reflexive: false,
    });
    g.run_pending();
    assert!(g.players[0].graveyard.is_empty(), "both targeted and exiled");
    assert_eq!(g.perms.iter().filter(|x| x.is_token()).count(), 1, "one copy of 4 mana");
}

/// Thorin's damage is "up to one target creature": the player at the table may decline, or
/// aim it at a creature of their own.
#[test]
fn thorins_damage_can_be_declined() {
    let db = db();
    let d = prep(&[
        db.get("Thorin, Mountain-king").unwrap().clone(),
        creature("Cub", "2", "2"),
        creature("Imp", "1", "1"),
        card("Axe", "{1}", "Artifact — Equipment", "Equip {1}", None),
    ]);
    for aim in [None, Some("Cub"), Some("Imp")] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let cub = put(&mut g, 0, 1);
        put(&mut g, 0, 3);
        let imp = put(&mut g, 1, 2);
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, min, .. } if prompt.contains("damage - choose") => {
                assert_eq!(*min, 0);
                Answer::Pick(aim.map(|a| option(options, a)).into_iter().collect())
            }
            Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
            _ => Answer::Pass,
        });
        put(&mut g, 0, 0);
        assert_eq!((g.idx(cub).is_none(), g.idx(imp).is_none()), (aim == Some("Cub"), aim == Some("Imp")), "{aim:?}");
    }
}

/// "Any target" offers ourselves, and no player with hexproof (CR 702.11c).
#[test]
fn damage_to_any_target_offers_every_legal_player() {
    let d = prep(&[
        card("Spark", "{2}{R}", "Creature — Wizard", "When this creature enters, it deals 3 damage to any target.", Some(("1", "1"))),
        card("Aegis", "{2}{W}", "Enchantment", "You have hexproof.", None),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    put(&mut g, 1, 1);
    let life = g.players[0].life;
    human(&mut g, |ask, _| match ask {
        Ask::Pick { options, .. } => {
            assert!(!options.iter().any(|o| o.starts_with("P1")), "{options:?}");
            assert!(options.iter().any(|o| o.starts_with("P2")), "{options:?}");
            Answer::Pick(vec![option(options, "You (")])
        }
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    assert_eq!(life - g.players[0].life, 3);
}

/// "4 damage to any target and 3 damage to each of up to two other targets" (Drakuseth): a
/// player already chosen isn't offered again, the first is required and the others aren't.
#[test]
fn drakuseths_other_targets_are_others() {
    let db = db();
    let d = prep(&[db.get("Drakuseth, Maw of Flames").unwrap().clone(), creature("Cub", "2", "2")]);
    for (picks, want) in [
        (["You (", "P1", "Drakuseth"], (4, 3, 3)),
        (["P1", "You (", ""], (3, 4, 0)),
        (["P1", "", ""], (0, 4, 0)),
    ] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let drak = put(&mut g, 0, 0);
        let life = [g.players[0].life, g.players[1].life];
        let round = Cell::new(0);
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, min, .. } if prompt.contains("damage - choose") => {
                let k = round.replace(round.get() + 1);
                assert_eq!(*min, (k == 0) as usize, "round {k}");
                for p in picks[..k].iter().filter(|p| !p.is_empty()) {
                    assert!(!options.iter().any(|o| o.contains(p)), "{p} again: {options:?}");
                }
                Answer::Pick(Some(picks[k]).filter(|p| !p.is_empty()).map(|p| option(options, p)).into_iter().collect())
            }
            _ => Answer::Pass,
        });
        g.log = Some(Vec::new());
        fire(&mut g, drak, "4 damage to any target");
        let got = (life[0] - g.players[0].life, life[1] - g.players[1].life, perm(&g, drak).damage);
        assert_eq!(got, want, "{picks:?}: {:#?}", g.log);
    }
}

/// "3 damage divided as you choose among one, two, or three targets" (Gandalf, Spark
/// Starter): players and creatures together, at least one target and at most three.
#[test]
fn divided_damage_may_mix_players_and_creatures() {
    let db = db();
    let d = prep(&[
        db.get("Gandalf, Spark Starter").unwrap().clone(),
        creature("Cub", "2", "2"),
        card("Aegis", "{2}{W}", "Enchantment", "You have hexproof.", None),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    let cub = put(&mut g, 1, 1);
    put(&mut g, 2, 2);
    let life = g.players[1].life;
    human(&mut g, |ask, _| match ask {
        Ask::Pick { prompt, options, min, max, .. } if prompt.contains("Divide 3 damage") => {
            assert_eq!((*min, *max), (1, 3));
            assert!(!options.iter().any(|o| o.starts_with("P2")), "hexproof: {options:?}");
            assert!(options.iter().any(|o| o.starts_with("You (")), "{options:?}");
            Answer::Pick(vec![option(options, "P1"), option(options, "Cub")])
        }
        Ask::Number { .. } => Answer::Num(2),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    assert_eq!((life - g.players[1].life, perm(&g, cub).damage), (2, 1));
}

/// "7 damage divided as you choose among one or two targets": two at most.
#[test]
fn divided_damage_keeps_to_its_number_of_targets() {
    let d = prep(&[
        card("Blast", "{2}{R}", "Creature — Wizard", "When this creature enters, it deals 7 damage divided as you choose among one or two targets.", Some(("1", "1"))),
        creature("Cub", "2", "2"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let cub = put(&mut g, 1, 1);
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { prompt, options, max, .. } if prompt.contains("Divide 7 damage") => {
            assert_eq!(*max, 2);
            assert!(options.len() > 2, "{options:?}");
            Answer::Pick(vec![option(options, "P1"), option(options, "Cub")])
        }
        Ask::Number { .. } => Answer::Num(5),
        _ => Answer::Pass,
    });
    let life = g.players[1].life;
    put(&mut g, 0, 0);
    g.sba();
    assert!(!asks.borrow().is_empty());
    assert_eq!((life - g.players[1].life, g.idx(cub).is_none()), (5, true));
}

/// Magnificent End for {1}{W} "if it targets a tapped creature": only a tapped one is offered,
/// not our own untapped creature. With the mana for its full cost, any creature may be named.
#[test]
fn a_spell_cast_for_less_keeps_to_its_target() {
    let db = db();
    let d = prep(&[
        db.get("Magnificent End").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        creature("Cub", "2", "2"),
        creature("Giant", "4", "4"),
        creature("Imp", "1", "1"),
    ]);
    // (lands, pays in full, the target)
    for (n, full, aim) in [(2, false, "Imp"), (5, false, "Imp"), (5, true, "Cub"), (5, true, "Giant")] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let ours = put(&mut g, 0, 2);
        let (giant, imp) = (put(&mut g, 1, 3), put(&mut g, 1, 4));
        let i = g.idx(imp).unwrap();
        g.perms[i].tapped = true;
        for _ in 0..n {
            put(&mut g, 0, 1);
        }
        g.players[0].hand = vec![0];
        let asks = human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, .. } if prompt.contains("what will it target") => Answer::Pick(vec![full as usize]),
            Ask::Pick { options, prompt, .. } if prompt.contains("damage - choose") => {
                assert_eq!(options.len(), if full { 3 } else { 1 }, "{options:?}");
                Answer::Pick(vec![option(options, aim)])
            }
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.sba();
        let gone = |id: u32| g.idx(id).is_none();
        assert_eq!((gone(ours), gone(giant), gone(imp)), (aim == "Cub", aim == "Giant", aim == "Imp"), "{n} {aim}");
        let asked = asks.borrow().iter().any(|a| matches!(a, Ask::Pick { prompt, .. } if prompt.contains("what will it target")));
        assert_eq!(asked, n == 5);
        let tapped = g.perms.iter().filter(|x| x.is(T_LAND) && x.tapped).count();
        assert_eq!(tapped, if full { 5 } else { 2 });
    }
}

/// "Target creature" is any creature for the player at the table: their own for removal, an
/// opponent's for a boost, one whose ward they can't pay. The bot's kind of choice is suggested.
#[test]
fn target_creature_offers_every_legal_one() {
    let d = prep(&[
        card("Doom", "{B}", "Instant", "Destroy target creature.", None),
        card("Growth", "{G}", "Instant", "Target creature gets +3/+3 until end of turn.", None),
        card("Snare", "{B}", "Instant", "Destroy target creature an opponent controls.", None),
        creature("Cub", "2", "2"),
        creature("Imp", "1", "1"),
        card("Sentry", "{4}", "Creature — Giant", "Ward {9}", Some(("4", "4"))),
        card("Ghost", "{4}", "Creature — Spirit", "Hexproof", Some(("4", "4"))),
        card("Command Tower", "", "Land", "{T}: Add one mana of any color.", None),
    ]);
    for (spell, aim, all, first) in [
        (0, "Cub", 3, "Imp"),
        (0, "Sentry", 3, "Imp"),
        (1, "Imp", 3, "Cub"),
        (2, "Imp", 2, "Imp"),
    ] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let cub = put(&mut g, 0, 3);
        let (imp, sentry) = (put(&mut g, 1, 4), put(&mut g, 1, 5));
        put(&mut g, 1, 6);
        put(&mut g, 0, 7);
        g.players[0].hand = vec![spell];
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { options, suggested, .. } => {
                assert_eq!(options.len(), all, "{options:?}");
                assert_eq!(*suggested, vec![option(options, first)], "{options:?}");
                Answer::Pick(vec![option(options, aim)])
            }
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.sba();
        let alive = [cub, imp, sentry].map(|id| g.idx(id).is_some());
        match (spell, aim) {
            (0, "Cub") => assert_eq!(alive, [false, true, true]),
            (0, _) => assert_eq!(alive, [true; 3], "the ward counters it"),
            (1, _) => assert_eq!(perm(&g, imp).p, 4),
            _ => assert_eq!(alive, [true, false, true]),
        }
    }
}

/// Divided damage nothing dies to: the bot's plan, all of it at one player, is suggested.
#[test]
fn divided_damage_that_kills_nothing_suggests_a_player() {
    let d = prep(&[
        card("Blast", "{2}{R}", "Creature — Wizard", "When this creature enters, it deals 7 damage divided as you choose among one or two targets.", Some(("1", "1"))),
        creature("Colossus", "9", "9"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 1, 1);
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { options, suggested, .. } => {
            assert_eq!(*suggested, vec![option(options, "P1 (")]);
            Answer::Pick(suggested.clone())
        }
        _ => Answer::Pass,
    });
    let life = g.players[1].life;
    put(&mut g, 0, 0);
    assert_eq!((asks.borrow().len(), life - g.players[1].life), (1, 7));
}

/// Our own tapped creature earns Magnificent End's discount too, a hexproof one of theirs
/// doesn't, and the full cost isn't offered when no other creature could be the target.
#[test]
fn our_own_tapped_creature_earns_the_discount() {
    let db = db();
    let d = prep(&[
        db.get("Magnificent End").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        creature("Cub", "2", "2"),
        card("Ghost", "{4}", "Creature — Spirit", "Hexproof", Some(("4", "4"))),
    ]);
    for (mine, lands, cast) in [(true, 2, true), (true, 5, true), (false, 2, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let cub = put(&mut g, 0, 2);
        let ghost = put(&mut g, 1, 3);
        let i = g.idx(if mine { cub } else { ghost }).unwrap();
        g.perms[i].tapped = true;
        for _ in 0..lands {
            put(&mut g, 0, 1);
        }
        g.players[0].hand = vec![0];
        human(&mut g, |ask, _| match ask {
            Ask::Pick { options, prompt, .. } => {
                assert!(!prompt.contains("what will it target"), "nothing else to aim at");
                assert_eq!(options.len(), 1, "{options:?}");
                Answer::Pick(vec![0])
            }
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        assert_eq!(g.cast(0, Src::Hand(0), CastOpts::default()), cast);
        g.sba();
        assert_eq!(g.idx(cub).is_none(), cast);
        assert!(!g.ext.full_price);
        assert_eq!(g.perms.iter().filter(|x| x.is(T_LAND) && x.tapped).count(), if cast { 2 } else { 0 });
    }
}

/// The full cost a person chose is for that spell alone: a bot's own discount spell, and the
/// person's next one, cost less as before.
#[test]
fn the_full_cost_is_for_one_spell() {
    let db = db();
    let d = prep(&[
        db.get("Magnificent End").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        creature("Cub", "2", "2"),
        creature("Imp", "1", "1"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ids = [put(&mut g, 0, 2), put(&mut g, 1, 3)];
    for id in ids {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
    }
    put(&mut g, 1, 2);
    for _ in 0..5 {
        put(&mut g, 0, 1);
    }
    g.players[0].hand = vec![0, 0];
    g.players[1].hand = vec![0];
    human(&mut g, |ask, _| match ask {
        Ask::Pick { prompt, .. } if prompt.contains("what will it target") => Answer::Pick(vec![1]),
        Ask::Pick { options, .. } => Answer::Pick(vec![option(options, "(P1)")]),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    let cost = |g: &Game, p: usize| g.cast_plan(p, Src::Hand(0), CastOpts::default()).unwrap().0;
    let cheap = cost(&g, 0);
    g.ext.full_price = true;
    assert_eq!(cost(&g, 1), cheap, "the bot's");
    assert_ne!(cost(&g, 0), cheap);
    g.ext.full_price = false;
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(!g.ext.full_price);
    assert_eq!(cost(&g, 0), cheap);
}

/// "For each opponent, exile up to one target nonland permanent that player controls"
/// (Celebrate the Mountain-king): each prompt lists that opponent's, wards we can't pay too.
#[test]
fn each_opponents_prompt_lists_only_theirs() {
    let db = db();
    let d = prep(&[
        db.get("Celebrate the Mountain-king").unwrap().clone(),
        creature("Cub", "2", "2"),
        card("Sentry", "{4}", "Creature — Giant", "Ward {9}", Some(("4", "4"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    for p in 0..3 {
        put(&mut g, p, 1);
        put(&mut g, p, 2);
    }
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 0);
    let asks = asks.borrow();
    let lists: Vec<&Vec<String>> = asks
        .iter()
        .filter_map(|a| match a {
            Ask::Pick { prompt, options, .. } if prompt.contains("choose up to") => Some(options),
            _ => None,
        })
        .collect();
    assert_eq!(lists.len(), 2, "{asks:?}");
    for (k, list) in lists.iter().enumerate() {
        assert_eq!(list.len(), 2, "{list:?}");
        assert!(list.iter().all(|o| o.contains(&format!("(P{})", k + 1))), "{list:?}");
    }
}

/// "You may tap target creature" with only our own to tap, which no bot would: it is aimed at
/// one of them (CR 603.3d), and left alone as it resolves.
#[test]
fn a_may_with_only_our_own_target_can_be_declined() {
    let d = prep(&[
        card("Net", "{2}", "Creature — Wizard", "When this creature enters, you may tap target creature.", Some(("1", "1"))),
        creature("Cub", "2", "2"),
    ]);
    for yes in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let cub = put(&mut g, 0, 1);
        let asks = human(&mut g, move |ask, _| match ask {
            Ask::Pick { options, .. } => Answer::Pick(vec![option(options, "Cub")]),
            Ask::YesNo { .. } => Answer::Yes(yes),
            _ => Answer::Pass,
        });
        put(&mut g, 0, 0);
        assert_eq!(perm(&g, cub).tapped, yes, "{:?}", asks.borrow());
    }
}

/// Rite of Replication with the best creature hexproof: the pick suggested, and made when the
/// player leaves it to the bot, is one that can be targeted.
#[test]
fn a_copy_left_to_the_bot_is_of_a_legal_target() {
    let db = db();
    let d = prep(&[
        db.get("Rite of Replication").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        creature("Imp", "1", "1"),
        creature("Giant", "4", "4"),
        card("Ghost", "{8}", "Creature — Spirit", "Hexproof\nFlying", Some(("9", "9"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for c in [2, 3, 4] {
        put(&mut g, 1, c);
    }
    for _ in 0..4 {
        put(&mut g, 0, 1);
    }
    g.players[0].hand = vec![0];
    human(&mut g, |ask, _| match ask {
        Ask::Pick { options, suggested, .. } => {
            assert_eq!(options.len(), 2, "{options:?}");
            assert_eq!(*suggested, vec![option(options, "Giant")]);
            Answer::Auto
        }
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.p == 4).count(), 1);
}

/// Depower, "target creature gets -4/-0": our own attacker, for less, when it is the only
/// attacker; one of theirs that isn't attacking for the full cost; not cast without a target.
#[test]
fn depower_needs_a_target_and_may_take_ours() {
    let db = db();
    let d = prep(&[
        db.get("Depower").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        creature("Cub", "2", "2"),
        creature("Ogre", "5", "5"),
        card("Ghost", "{4}", "Creature — Spirit", "Hexproof", Some(("4", "4"))),
        card("Shade", "{4}", "Creature — Spirit", "Shroud", Some(("4", "4"))),
    ]);
    // (our attacker, theirs, lands, full cost; the target, lands tapped)
    for (ours, theirs, lands, full, want) in [
        (Some(2), None, 1, false, Some(("Cub", 1))),
        (Some(2), Some(3), 7, false, Some(("Cub", 1))),
        (Some(2), Some(3), 7, true, Some(("Ogre", 3))),
        (Some(5), Some(3), 1, false, None),
        (Some(5), Some(3), 7, false, Some(("Ogre", 3))),
        (None, Some(4), 7, false, None),
        (None, None, 7, false, None),
    ] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        if let Some(c) = ours {
            let id = put(&mut g, 0, c);
            let i = g.idx(id).unwrap();
            g.perms[i].attacking = true;
        }
        if let Some(c) = theirs {
            put(&mut g, 1, c);
        }
        for _ in 0..lands {
            put(&mut g, 0, 1);
        }
        g.players[0].hand = vec![0];
        g.players[0].library = vec![1; 5].into();
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, .. } if prompt.contains("what will it target") => Answer::Pick(vec![full as usize]),
            Ask::Pick { options, .. } => Answer::Pick(vec![option(options, want.unwrap().0)]),
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        assert_eq!(g.cast(0, Src::Hand(0), CastOpts::default()), want.is_some(), "{ours:?} {theirs:?} {lands}");
        let tapped = g.perms.iter().filter(|x| x.is(T_LAND) && x.tapped).count();
        assert_eq!(tapped, want.map_or(0, |w| w.1), "{ours:?} {theirs:?} {lands}");
        let weak: Vec<String> = g.perms.iter().filter(|x| x.temp_p < 0).map(|x| g.perm_name(x)).collect();
        assert_eq!(weak, want.map(|w| w.0.to_string()).into_iter().collect::<Vec<_>>());
    }
}

/// The counter mode of Icy Reception, cast with an empty stack, is marked as having no legal
/// target: the spell itself, on the stack by then, isn't one.
#[test]
fn a_counter_mode_without_a_spell_is_marked() {
    let db = db();
    let d = prep(&[
        db.get("Icy Reception").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        creature("Cub", "2", "2"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let cub = put(&mut g, 1, 2);
    put(&mut g, 0, 1);
    put(&mut g, 0, 1);
    g.players[0].hand = vec![0];
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { options, .. } if options.iter().any(|o| o.contains("ounter target")) => {
            assert_eq!(options.iter().filter(|o| o.contains("(no legal target)")).count(), 1, "{options:?}");
            Answer::Pick(vec![options.iter().position(|o| !o.contains("(no legal target)")).unwrap()])
        }
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        Ask::Pay { .. } => Answer::Auto,
        _ => Answer::Pass,
    });
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let modes = |a: &Ask| matches!(a, Ask::Pick { options, .. } if options.iter().any(|o| o.contains("(no legal target)")));
    assert!(asks.borrow().iter().any(modes), "{:?}", asks.borrow());
    assert_eq!(perm(&g, cub).temp_p, -5);
}

fn knife() -> Card {
    card("Night Knife", "{1}{B}", "Sorcery", "Destroy target creature an opponent controls.", None)
}

/// Etali casts no spell at nothing (CR 601.2c), and its bot none that has only a target on
/// the wrong side: ours for Swords to Plowshares, theirs for Giant Growth.
#[test]
fn etali_leaves_spells_without_a_useful_target() {
    let db = db();
    let get = |n: &str| db.get(n).unwrap().clone();
    let d = prep(&[
        get("Etali, Primal Storm"),
        get("Counterspell"),
        get("Giant Growth"),
        get("Swords to Plowshares"),
        creature("Cub", "2", "2"),
    ]);
    // (Their library's top card, is it cast with their Cub in play, and without it?)
    for (top, with_cub, alone) in [(1, false, false), (2, true, true), (3, true, false), (4, true, true)] {
        for (cub, cast) in [(true, with_cub), (false, alone)] {
            let mut g = game(&[&d, &d]);
            g.active = 0;
            let etali = put(&mut g, 0, 0);
            if cub {
                put(&mut g, 1, 4);
            }
            g.players[0].library.clear();
            g.players[1].library = vec![top].into();
            fire(&mut g, etali, "attacks");
            assert_eq!(!g.players[1].exile.contains(&top), cast, "card {top}, their Cub {cub}: {:?}", g.log);
        }
    }
    // Giant Growth with only their creature: legal, and no use to the bot.
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 4);
    assert!(g.free_cast_legal(0, (0, 2)) && !g.free_cast_useful(0, (0, 2)));
}

/// The player at the table isn't offered Etali's spells that have no legal target.
#[test]
fn etali_offers_the_player_only_what_can_be_cast() {
    let db = db();
    let d0 = prep(&[db.get("Etali, Primal Storm").unwrap().clone(), creature("Cub", "2", "2")]);
    let d1 = prep(&[db.get("Counterspell").unwrap().clone()]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let etali = put(&mut g, 0, 0);
    g.players[0].library = vec![1].into();
    g.players[1].library = vec![0].into();
    let asks = human(&mut g, |ask, _| match ask {
        Ask::Pick { suggested, .. } => Answer::Pick(suggested.clone()),
        _ => Answer::Pass,
    });
    fire(&mut g, etali, "attacks");
    let offered: Vec<Vec<String>> = asks
        .borrow()
        .iter()
        .filter_map(|a| match a {
            Ask::Pick { prompt, options, .. } if prompt.contains("without paying") => Some(options.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(offered.len(), 1);
    assert!(offered[0].iter().any(|o| o.contains("Cub")) && !offered[0].iter().any(|o| o.contains("Counterspell")), "{offered:?}");
    assert_eq!(named(&g, 0, "Cub"), 1);
}

/// Black Widow, Super Spy: a card without a legal target can't be cast, so she gets the
/// counter; with one it is cast.
#[test]
fn black_widow_grows_when_the_card_has_no_target() {
    let db = db();
    let d = prep(&[
        db.get("Black Widow, Super Spy").unwrap().clone(),
        db.get("Swords to Plowshares").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
        creature("Cub", "2", "2"),
    ]);
    for theirs in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let widow = put(&mut g, 0, 0);
        put(&mut g, 0, 2);
        let cub = theirs.then(|| put(&mut g, 1, 3));
        let i = g.idx(widow).unwrap();
        g.perms[i].hit_turn = 1 << 1;
        g.players[1].library = vec![1].into();
        fire(&mut g, widow, "exiles cards from the top");
        assert_eq!(perm(&g, widow).counters, i16::from(!theirs), "{:?}", g.log);
        assert_eq!(g.players[1].exile.contains(&1), !theirs);
        assert!(cub.is_none_or(|c| g.idx(c).is_none()));
    }
}

/// "You may cast a spell from your hand without paying": the list holds what can be cast.
#[test]
fn a_free_spell_from_hand_is_offered_only_with_a_target() {
    let gate = card(
        "Gate",
        "{1}",
        "Artifact",
        "When this artifact enters, you may cast a spell with mana value 4 or less from your hand without paying its mana cost.",
        None,
    );
    for theirs in [false, true] {
        let d = prep(&[gate.clone(), knife(), creature("Cub", "2", "2")]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        if theirs {
            put(&mut g, 1, 2);
        }
        let id = put(&mut g, 0, 0);
        g.players[0].hand = vec![1, 2];
        let log: Log = Default::default();
        let l2 = log.clone();
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, suggested, .. } => {
                if prompt.contains("without paying") {
                    l2.borrow_mut().extend(options.iter().cloned());
                }
                Answer::Pick(suggested.clone())
            }
            Ask::YesNo { .. } => Answer::Yes(true),
            _ => Answer::Pass,
        });
        fire(&mut g, id, "from your hand");
        assert!(picked(&log, "Cub"), "{:?}", log.borrow());
        assert_eq!(picked(&log, "Knife"), theirs, "{:?}", log.borrow());
    }
}

/// Uldaros Theorix: the player may exile a card whose copy can't be cast. It isn't offered
/// then, and it left the graveyard all the same (Along the Crooked Way sees a creature go).
#[test]
fn uldaros_exiles_a_card_whose_copy_cannot_be_cast() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Island", 'U'),
        db.get("Uldaros Theorix").unwrap().clone(),
        knife(),
        db.get("Along the Crooked Way").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..5 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 0, 1);
    put(&mut g, 0, 4);
    g.players[0].hand = vec![2];
    g.players[0].graveyard = vec![3];
    let log = wants(&mut g, "Cast Uldaros", "Copy which cards", "Knife");
    g.human_main(0, false);
    assert!(picked(&log, "Copy which cards"), "{:?}", log.borrow());
    assert!(!picked(&log, "Cast which of the copies"), "{:?}", log.borrow());
    assert!(g.players[0].exile.contains(&3) && g.players[0].graveyard.is_empty());
    assert!(!g.log.as_ref().is_some_and(|l| l.iter().any(|x| x.contains("casts a copy"))));
    assert_eq!(g.perms.iter().filter(|x| x.is_token()).count(), 1, "the amassed Army: {:?}", g.log);
}

/// Origin of the Avengers II: "you may put a Hero ... onto the battlefield. If you don't, draw a
/// card". The card pick is the only question; picking none draws.
#[test]
fn declining_the_hero_draws_a_card() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Origin of the Avengers").unwrap().clone(),
        db.get("Hero in Training").unwrap().clone(),
    ]);
    for take in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let id = put(&mut g, 0, 1);
        g.players[0].hand = vec![2];
        g.players[0].library = vec![0; 5].into();
        let asks = human(&mut g, move |ask, _| match ask {
            Ask::Pick { .. } => Answer::Pick(if take { vec![0] } else { vec![] }),
            Ask::YesNo { .. } => Answer::Yes(false),
            _ => Answer::Pass,
        });
        fire(&mut g, id, "hero creature card");
        assert_eq!(asks.borrow().len(), 1, "one question");
        assert_eq!(named(&g, 0, "Hero in Training"), usize::from(take));
        // (The Hero draws one itself as it enters.)
        assert_eq!(g.players[0].hand, if take { vec![0] } else { vec![2, 0] });
    }
}

/// Ramos, Dragon Engine tapped by hand: {W}{W}{U}{U}{B}{B}{R}{R}{G}{G}, not ten of one colour.
#[test]
fn ramos_by_hand_makes_two_of_each() {
    let db = db();
    let d = prep(&[Card::basic_land("Plains", 'W'), db.get("Ramos, Dragon Engine").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let id = put(&mut g, 0, 1);
    let i = g.idx(id).unwrap();
    g.perms[i].counters = 5;
    let asks = human(&mut g, |_, _| Answer::Pass);
    g.human_tap(0, id, 4);
    assert_eq!(g.pool_units(0).iter().fold([0; 5], |mut n, u| {
        n[u.1.trailing_zeros() as usize] += 1;
        n
    }), [2; 5]);
    assert!(asks.borrow().is_empty());
}

/// Player 0 resolves the ability of `name` whose text contains `what`, answering every
/// yes/no question with `yes` and every pick with `pick` (options by name; none of them when
/// they may). Three lands and Hero in Training are out; the library's top cards are
/// `top` (first on top). Returns the game and what was asked.
fn answers(
    name: &str,
    what: &str,
    top: &[&str],
    yes: bool,
    pick: &'static [&'static str],
) -> (Game<'static>, Vec<String>) {
    let db = db();
    let spare = |n: &str| db.get(n).unwrap().clone();
    let mut cards = vec![
        spare(name),
        Card::basic_land("Mountain", 'R'),
        spare("Hero in Training"),
        spare("Quick-Draw Katana"),
    ];
    let first = cards.len() as u16;
    cards.extend(top.iter().map(|n| spare(n)));
    let d: &'static _ = Box::leak(Box::new(prep(&cards)));
    let mut g = game(&[d, d]);
    g.active = 0;
    for _ in 0..3 {
        put(&mut g, 0, 1);
    }
    put(&mut g, 0, 2);
    let permanent = g.players[0].cards[0].is_permanent();
    let id = permanent.then(|| put(&mut g, 0, 0));
    g.pending.clear();
    // (Whatever it did on entering is undone.)
    g.players[0].life = 40;
    for p in 0..2 {
        g.players[p].hand.clear();
        g.players[p].graveyard.clear();
        g.players[p].library = vec![1; 6].into();
        g.players[p].library.extend((0..top.len() as u16).rev().map(|k| first + k));
    }
    // (The opponent holds the first of them; Hero in Training attacks.)
    g.players[1].hand.extend((!top.is_empty()).then_some(first));
    let hero = g.perms.iter().position(|x| x.card == Some((0, 2))).unwrap();
    g.perms[hero].attacking = true;
    let k = g.players[0].cards[0]
        .abilities
        .iter()
        .position(|a| a.text.contains(what))
        .unwrap_or_else(|| panic!("no ability with {:?}", what));
    let log: Log = Default::default();
    let l = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick { prompt, options, min, .. } => {
            l.borrow_mut().push(format!("{prompt} {options:?}"));
            let mut out: Vec<usize> = Vec::new();
            for n in pick {
                if let Some(k) = options.iter().position(|o| o.contains(n)) {
                    out.push(k);
                }
            }
            for k in 0..options.len() {
                if out.len() < *min && !out.contains(&k) {
                    out.push(k);
                }
            }
            Answer::Pick(out)
        }
        Ask::YesNo { prompt, .. } => {
            l.borrow_mut().push(prompt.clone());
            Answer::Yes(yes)
        }
        _ => Answer::Auto,
    });
    g.pending.push(Pending {
        ctrl: 0,
        source: id,
        card: (0, 0),
        back: false,
        ability: k as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: Some(3),
        cast: false,
        that_player: None,
        reflexive: false,
    });
    g.run_pending();
    let asked = log.borrow().clone();
    (g, asked)
}

fn on_table(g: &Game, name: &str) -> usize {
    g.perms
        .iter()
        .filter(|x| x.ctrl == 0 && x.card.is_some_and(|r| g.card(r).name == name))
        .count()
}

/// Declining the optional part of an ability leaves the rest of it: the cards are milled and
/// the life is gained, the counters are put.
#[test]
fn no_to_a_you_may_skips_only_that_part() {
    let top = ["Iron Hills Blacksmith", "Boltwave"];
    let (g, _) = answers("Rapid Rescue", "mill two", &top, false, &[]);
    assert_eq!((g.players[0].graveyard.len(), g.players[0].hand.len()), (2, 0));
    assert_eq!(g.players[0].life, 42);
    let (g, _) = answers("Rapid Rescue", "mill two", &top, false, &["Blacksmith"]);
    assert_eq!((g.players[0].graveyard.len(), g.players[0].hand.len()), (1, 1));
    assert_eq!(g.players[0].life, 42);

    // Crawling Barrens: two counters either way, a creature only on yes.
    for yes in [false, true] {
        let (g, asked) = answers("Crawling Barrens", "elemental", &[], yes, &[]);
        let x = g.perms.iter().find(|x| x.card == Some((0, 0))).unwrap();
        assert_eq!((x.counters, x.is_creature()), (2, yes));
        assert!(asked.len() == 1 && asked[0].contains("\"you may have it become"), "{asked:?}");
    }
    // Old Thrush: 2 life either way.
    for yes in [false, true] {
        let (g, asked) = answers("Old Thrush", "gain 2 life", &["Boltwave"], yes, &["Mountain"]);
        assert_eq!(g.players[0].life, 42);
        assert_eq!(*g.players[0].library.last().unwrap() == 1, yes);
        assert_eq!(asked.len(), 1 + yes as usize, "{asked:?}");
    }
    // Way of the Paradox: nothing to ask, the life is gained.
    let (g, asked) = answers("Way of the Paradox", "gain 1 life", &[], false, &[]);
    assert_eq!((g.players[0].life, asked.len()), (41, 0));
    // Chandra: 2 damage is what happens if the player doesn't cast it (Boltwave deals 3).
    for (yes, life, exiled) in [(false, 38, 1), (true, 37, 0)] {
        let what = "you may cast that card";
        let (g, _) = answers("Chandra, Torch of Defiance", what, &["Boltwave"], yes, &[]);
        assert_eq!((g.players[1].life, g.players[0].exile.len()), (life, exiled));
    }
    // Cloak and Dagger: the opponent's card is exiled only if it's picked.
    for (pick, held) in [(&[][..], 1), (&["Boltwave"][..], 0)] {
        let what = "they reveal their hand";
        let (g, asked) = answers("Cloak and Dagger, Entwined", what, &["Boltwave"], true, pick);
        assert_eq!(g.players[1].hand.len(), held, "{asked:?}");
    }
}

/// "You may" is the first thing an ability says, or a later part of it.
#[test]
fn where_a_you_may_stands() {
    use super::compile::may_comes_first as first;
    assert!(first("when ~ enters, you may draw a card. if you do, discard a card."));
    assert!(first("draw a card."));
    assert!(!first("draw a card. you may discard a card."));
    assert!(!first("draw a card, then you may discard a card."));
    assert!(!first("copy that spell and you may choose new targets for the copy."));
}

/// The question about free spells says how many may be cast.
#[test]
fn the_free_spell_question_says_how_many() {
    let top = ["Boltwave", "Hero in Training", "Iron Hills Blacksmith"];
    for (card, what, says) in [
        ("Cosmic Cube", "you may cast a spell from among them", "(one, or none)"),
        ("Doom Reigns Supreme", "you may cast up to two spells", "(up to 2, or none)"),
        ("Etali, Primal Storm", "cast any number of spells", "(any of them, or none)"),
    ] {
        let (_, asked) = answers(card, what, &top, true, &[]);
        assert!(asked.iter().any(|a| a.contains(says)), "{card}: {asked:?}");
    }
}

/// Player 1 casts `spell` at player 0's Speedball, whose player picks the new target named
/// `pick` ("" for none; `None`: a bot plays him). Both have a Hero in Training; player 2 has a
/// creature with ward {1}.
fn speedball(spell: &str, pick: Option<&'static str>, mana: usize) -> (Game<'static>, [u32; 4]) {
    let db = db();
    let spare = |n: &str| db.get(n).unwrap().clone();
    let d: &'static _ = Box::leak(Box::new(prep(&[
        spare("Speedball, New Warrior"),
        spare("Hero in Training"),
        spare(WARDED),
        spare(spell),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Swamp", 'B'),
    ])));
    let mut g = game(&[d, d, d]);
    g.active = 1;
    let ids = [put(&mut g, 0, 0), put(&mut g, 0, 1), put(&mut g, 1, 1), put(&mut g, 2, 2)];
    for _ in 0..mana {
        put(&mut g, 1, 4);
        put(&mut g, 1, 5);
    }
    if let Some(pick) = pick {
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, .. } if prompt.contains("which new target") => {
                let exact = options.iter().position(|o| o == pick);
                let k = exact
                    .or_else(|| options.iter().position(|o| !pick.is_empty() && o.contains(pick)));
                Answer::Pick(k.into_iter().collect())
            }
            _ => Answer::Auto,
        });
    }
    g.players[1].hand = vec![3];
    g.focus = Some(ids[0]);
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    g.sba();
    (g, ids)
}
const WARDED: &str = "Unflinching Hortimancer";

/// "You may choose new targets for that spell" (Speedball).
#[test]
fn speedball_sends_a_spell_elsewhere() {
    let gone = |g: &Game, id: u32| g.idx(id).is_none();
    // Kept: he takes the 3 damage as a 4/4. Moved: their own Hero, or their face, does.
    let (g, [ball, mine, theirs, _]) = speedball("Lightning Strike", Some(""), 2);
    assert!(!gone(&g, ball) && !gone(&g, mine) && !gone(&g, theirs));
    assert_eq!((perm(&g, ball).p, perm(&g, ball).damage), (4, 3));
    let (g, [ball, _, theirs, _]) = speedball("Lightning Strike", Some("(P1)"), 2);
    assert_eq!((gone(&g, theirs), perm(&g, ball).damage), (true, 0));
    let (g, [ball, ..]) = speedball("Lightning Strike", Some("P1"), 2);
    assert_eq!((g.players[1].life, perm(&g, ball).damage), (37, 0));
    // A bot moves it to the best creature that isn't its own.
    let (g, [ball, mine, ..]) = speedball("Lightning Strike", None, 2);
    assert_eq!((perm(&g, ball).damage, gone(&g, mine)), (0, false));
    // The new target's ward: countered unless the caster pays.
    for (mana, dead) in [(1, false), (2, true)] {
        let (g, [ball, _, _, warded]) = speedball("Lightning Strike", Some("(P2)"), mana);
        assert_eq!((perm(&g, ball).damage, gone(&g, warded)), (0, dead), "{mana}");
    }
}

/// "You may put ... from among them onto the battlefield": the player says which, or none.
#[test]
fn cards_put_onto_the_battlefield_from_the_top_are_picked() {
    let top = ["Iron Hills Blacksmith", "Boltwave", "Quick-Draw Katana", "Hero in Training"];
    // Genesis Wave with X = 3: any number of them.
    let wave = |pick| answers("Genesis Wave", "any number of permanent", &top, false, pick).0;
    let g = wave(&[]);
    assert_eq!((g.players[0].graveyard.len(), on_table(&g, "Iron Hills Blacksmith")), (3, 0));
    let g = wave(&["Katana"]);
    assert_eq!((on_table(&g, "Quick-Draw Katana"), on_table(&g, "Iron Hills Blacksmith")), (1, 0));
    let g = wave(&["Katana", "Blacksmith"]);
    assert_eq!((on_table(&g, "Quick-Draw Katana"), on_table(&g, "Iron Hills Blacksmith")), (1, 1));
    // Loot: one creature, or none.
    let loot =
        |pick| answers("Loot, Exuberant Explorer", "look at the top six", &top, false, pick).0;
    let g = loot(&[]);
    assert_eq!((on_table(&g, "Iron Hills Blacksmith"), on_table(&g, "Hero in Training")), (0, 1));
    let g = loot(&["Hero in Training"]);
    assert_eq!((on_table(&g, "Iron Hills Blacksmith"), on_table(&g, "Hero in Training")), (0, 2));
    let g = loot(&["Blacksmith"]);
    assert_eq!((on_table(&g, "Iron Hills Blacksmith"), on_table(&g, "Hero in Training")), (1, 1));
    // Nick Fury: his counters come either way.
    let fury = "Nick Fury, Agent of S.H.I.E.L.D.";
    for (pick, katanas) in [(&[][..], 0), (&["Katana"][..], 1)] {
        let (g, _) = answers(fury, "look at the top seven", &top, false, pick);
        let x = g.perms.iter().find(|x| x.card == Some((0, 0))).unwrap();
        assert_eq!((x.counters, on_table(&g, "Quick-Draw Katana")), (2, katanas));
    }
}

/// Black Widow's exiled card: the counter, the spell or neither.
#[test]
fn black_widow_offers_the_counter_or_the_spell() {
    for (pick, counters, life) in
        [(&[][..], 0, 40), (&["counter"][..], 1, 40), (&["Cast"][..], 0, 37)]
    {
        let (g, asked) =
            answers("Black Widow, Super Spy", "exile a nonland", &["Boltwave"], false, pick);
        let x = g.perms.iter().find(|x| x.card == Some((0, 0))).unwrap();
        assert_eq!((x.counters, g.players[1].life), (counters, life), "{asked:?}");
    }
}

/// "It gains your choice of trample, hexproof, or haste": the player's choice.
#[test]
fn a_choice_of_keywords_is_asked_for() {
    use super::compile::{DEATHTOUCH, HASTE, HEXPROOF, TRAMPLE};
    for (pick, kw) in
        [(&["trample"][..], TRAMPLE), (&["hexproof"][..], HEXPROOF), (&["haste"][..], HASTE)]
    {
        let (g, asked) = answers("Hungering Puppetbeast", "your choice of", &[], true, pick);
        let x = g.perms.iter().find(|x| x.card == Some((0, 0))).unwrap();
        for k in [TRAMPLE, HEXPROOF, HASTE] {
            assert_eq!(x.has(k), k == kw, "{pick:?} {asked:?}");
        }
        assert_eq!((x.counters, asked.len()), (1, 1), "{asked:?}");
    }
    // Hunter's Axe: the equipped creature, as it attacks.
    let db = db();
    let d = prep(&[
        db.get("Hunter's Axe").unwrap().clone(),
        db.get("Hero in Training").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    let hero = put(&mut g, 0, 1);
    let axe = put(&mut g, 0, 0);
    let i = g.idx(axe).unwrap();
    g.attach_to(i, hero);
    g.active = 0;
    human(&mut g, |ask, _| match ask {
        Ask::Pick { options, .. } => {
            Answer::Pick(options.iter().position(|o| o.contains("deathtouch")).into_iter().collect())
        }
        _ => Answer::Auto,
    });
    g.recalc();
    let snap = perm(&g, hero);
    g.emit_about(Ev::EachAttacker, 0, &snap);
    g.run_pending();
    assert!(perm(&g, hero).has(DEATHTOUCH) && !perm(&g, hero).has(TRAMPLE));
}

/// The new targets offered are legal ones, also where the limit is not in the slot's own
/// target: whose creatures fight, two players' creatures, a creature its caster owns,
/// "creatures and/or lands".
#[test]
fn speedballs_new_targets_are_legal() {
    // What his player is offered as `caster` casts `spell` at him, one line per target.
    let offered = |spell: &str, caster: usize| -> Vec<String> {
        let db = db();
        let spare = |n: &str| db.get(n).unwrap().clone();
        let d = prep(&[
            spare("Speedball, New Warrior"),
            spare("Hero in Training"),
            spare("Quick-Draw Katana"),
            Card::basic_land("Forest", 'G'),
            spare(spell),
        ]);
        let mut g = game(&[&d, &d, &d]);
        g.active = caster;
        let ball = put(&mut g, 0, 0);
        for p in 0..3 {
            put(&mut g, p, 1);
        }
        // A creature of player 2's that player 0 controls.
        let stolen = put(&mut g, 2, 1);
        let i = g.idx(stolen).unwrap();
        g.perms[i].ctrl = 0;
        put(&mut g, 0, 2);
        put(&mut g, 0, 3);
        let log: Log = Default::default();
        let l = log.clone();
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, .. } if prompt.contains("which new target") => {
                let mut o = options.clone();
                o.sort();
                l.borrow_mut().push(o.join(", "));
                Answer::Pick(vec![])
            }
            Ask::Pick { options, .. } => match options.iter().position(|o| o.contains("Speedball")) {
                Some(k) => Answer::Pick(vec![k]),
                None => Answer::Auto,
            },
            _ => Answer::Auto,
        });
        g.players[caster].hand = vec![4];
        g.focus = Some(ball);
        let back = spell == "Lake-town Mariners";
        assert!(g.cast(caster, Src::Hand(0), CastOpts { free: true, back, ..Default::default() }));
        let asked = log.borrow().clone();
        asked
    };
    let (h0, h1, h2) =
        ("Hero in Training 2/2 (P0)", "Hero in Training 2/2 (P1)", "Hero in Training 2/2 (P2)");
    // Fights: ours on one side, theirs on the other (Bushwhack, Epic Fight, Go Nuts!).
    let mine = format!("{h0}, {h0}");
    let fight = offered("Bushwhack", 0);
    assert_eq!((fight.len(), &fight[0]), (2, &mine));
    assert!(fight[1] == h1 || fight[1] == h2, "{fight:?}");
    // Two players' creatures: not a second one of the other target's player.
    let two = offered("Run Away Together", 0);
    assert_eq!(two.len(), 2);
    assert!(two[0] == format!("{mine}, {h1}") || two[0] == format!("{mine}, {h2}"), "{two:?}");
    assert!(two[1] == h1 || two[1] == h2, "{two:?}");
    // "You own": not the borrowed one.
    assert_eq!(offered("The Eagles Are Coming!", 0), [h0]);
    // The opponent stays; the permanent is the caster's.
    let gift = offered("Harmless Offering", 0);
    assert_eq!(gift.len(), 1, "{gift:?}");
    assert!(gift[0].contains("Forest") && !gift[0].contains("(P1)"), "{gift:?}");
    // Creatures and lands, no Equipment.
    let fishing = offered("Lake-town Mariners", 0);
    assert!(!fishing.is_empty());
    for o in &fishing {
        assert!(!o.contains("Katana") && !o.contains("(P1)"), "{fishing:?}");
    }
}

/// Speedball's new target "becomes the target" too (Old Fat Spider draws a card), and a
/// card that ties two targets together keeps them that way: Burglar's Plot exchanges
/// permanents that share a type, Fiery Annihilation's Equipment is on its creature.
#[test]
fn speedballs_new_targets_react_and_belong_together() {
    let db = db();
    let spare = |n: &str| db.get(n).unwrap().clone();
    let run = |spell: &str, back: bool, caster: usize, equip: bool, pick: &'static str| {
        let d: &'static _ = Box::leak(Box::new(prep(&[
            spare("Speedball, New Warrior"),
            spare("Old Fat Spider"),
            spare("Quick-Draw Katana"),
            Card::basic_land("Forest", 'G'),
            spare(spell),
        ])));
        let mut g = game(&[d, d, d]);
        g.active = caster;
        let ball = put(&mut g, 0, 0);
        put(&mut g, 2, 1);
        put(&mut g, 0, 3);
        put(&mut g, 2, 3);
        put(&mut g, 2, 2);
        if back {
            // (Burglar's Plot: a second creature on each side.)
            put(&mut g, 0, 1);
            put(&mut g, 2, 0);
        }
        let katana = put(&mut g, 0, 2);
        if equip {
            let i = g.idx(katana).unwrap();
            g.attach_to(i, ball);
        }
        let log: Log = Default::default();
        let l = log.clone();
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, .. } if prompt.contains("which new target") => {
                l.borrow_mut().push(options.join(", "));
                let k = options.iter().position(|o| !pick.is_empty() && o.contains(pick));
                Answer::Pick(k.into_iter().collect())
            }
            Ask::Pick { options, .. } => match options.iter().position(|o| o.contains("Speedball")) {
                Some(k) => Answer::Pick(vec![k]),
                None => Answer::Auto,
            },
            _ => Answer::Auto,
        });
        for p in 0..3 {
            g.players[p].library = vec![3; 5].into();
            g.players[p].hand.clear();
        }
        g.players[caster].hand = vec![4];
        g.focus = Some(ball);
        assert!(g.cast(caster, Src::Hand(0), CastOpts { free: true, back, ..Default::default() }));
        let asked = log.borrow().clone();
        (g, asked)
    };
    let (g, _) = run("Lightning Strike", false, 1, false, "Spider");
    assert_eq!(g.players[2].hand.len(), 1, "the Spider became the target");
    let (g, _) = run("Lightning Strike", false, 1, false, "");
    assert_eq!(g.players[2].hand.len(), 0);
    let (_, asked) = run("Fiery Annihilation", false, 1, false, "");
    assert_eq!(asked.len(), 1);
    assert!(run("Fiery Annihilation", false, 1, true, "").1.is_empty(), "the Equipment is a target");
    // The caster's Speedball for their creature: any creatures, no other permanent.
    let (_, asked) = run("Bilbo, Luckwearer", true, 0, false, "");
    assert_eq!(asked, ["Old Fat Spider 6/7 (P2), Old Fat Spider 6/7 (P0)"; 2]);
}

/// Bolt Bend in the hand of the player at the table: asked when an opponent's harmful spell
/// targets a permanent of theirs, or them.
#[test]
fn a_person_may_answer_with_bolt_bend() {
    let db = db();
    let spare = |n: &str| db.get(n).unwrap().clone();
    let spike = Card { name: "Searing Spike".into(), ..spare("Lightning Strike") };
    let d0 = prep(&[
        Card::basic_land("Mountain", 'R'),
        spare("Hero's Downfall"),
        spare("Hero in Training"),
        Card::basic_land("Swamp", 'B'),
        Card { oracle_text: "Searing Spike deals 3 damage to target player.".into(), ..spike },
    ]);
    let d1 = prep(&[
        Card::basic_land("Mountain", 'R'),
        spare("Bolt Bend"),
        spare("Ghalta, Primal Hunger"),
        spare("Hero in Training"),
    ]);
    // Returns the game, the ids of (their Hero, our Ghalta, our Hero) and what was asked.
    let play = |spell: u16, yes: bool, pick: &'static str| {
        let mut g = game(&[&d0, &d1]);
        g.active = 0;
        for _ in 0..3 {
            put(&mut g, 0, 0);
            put(&mut g, 0, 3);
        }
        put(&mut g, 1, 0);
        let ids = [put(&mut g, 0, 2), put(&mut g, 1, 2), put(&mut g, 1, 3)];
        g.players[1].hand = vec![1];
        g.players[0].hand = vec![spell];
        let log: Log = Default::default();
        let l = log.clone();
        let io = FnIo::new(move |ask: &Ask, _: &GameView| match ask {
            Ask::Pick { prompt, options, .. } if prompt.contains("Bolt Bend") => {
                l.borrow_mut().push(format!("{prompt} {options:?}"));
                let k = options.iter().position(|o| !pick.is_empty() && o.contains(pick));
                Answer::Pick(k.into_iter().collect())
            }
            Ask::YesNo { prompt, .. } if prompt.contains("Bolt Bend") => {
                l.borrow_mut().push(prompt.clone());
                Answer::Yes(yes)
            }
            _ => Answer::Auto,
        });
        g.human = Some(Box::new(HumanLink::new(1, PlayOptions::default(), Box::new(io))));
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.sba();
        let asked = log.borrow().clone();
        (g, ids, asked)
    };
    let alive = |g: &Game, ids: [u32; 3]| ids.map(|id| g.idx(id).is_some());
    let (g, ids, asked) = play(1, true, "(P0)");
    assert_eq!((alive(&g, ids), g.players[1].hand.len()), ([false, true, true], 0), "{asked:?}");
    let (g, ids, asked) = play(1, true, "Hero in Training 2/2 (P1)");
    assert_eq!((alive(&g, ids), g.players[1].hand.len()), ([true, true, false], 0), "{asked:?}");
    let (g, ids, asked) = play(1, true, "");
    assert_eq!((alive(&g, ids), g.players[1].hand.len()), ([true, false, true], 1), "{asked:?}");
    let (g, _, asked) = play(4, true, "P0");
    assert_eq!((g.players[0].life, g.players[1].life, asked.len()), (37, 40, 1), "{asked:?}");
    let (g, _, asked) = play(4, false, "");
    assert_eq!((g.players[0].life, g.players[1].life, asked.len()), (40, 37, 1), "{asked:?}");
}

/// Player 1 casts `name` at player 0, who holds Bolt Bend and answers `yes`, or picks the
/// first new target; player 2 watches. Everyone has a Hero in Training, player 1 a Watcher that
/// draws a card whenever its controller's ability targets something. Returns the game and
/// what was asked about Bolt Bend.
fn bend_against(name: &str, yes: bool) -> (Game<'static>, Vec<String>) {
    let db = db();
    let spare = |n: &str| db.get(n).unwrap().clone();
    let watch = "Whenever a player or permanent becomes the target of an ability you control, draw a card.";
    let d: &'static _ = Box::leak(Box::new(prep(&[
        Card::basic_land("Mountain", 'R'),
        spare("Bolt Bend"),
        spare("Hero in Training"),
        spare(name),
        card("Watcher", "{1}", "Artifact", watch, None),
        spare("Boltwave"),
    ])));
    let mut g = game(&[d, d, d]);
    g.active = 1;
    for _ in 0..4 {
        put(&mut g, 0, 0);
    }
    for p in 0..3 {
        put(&mut g, p, 2);
        g.players[p].library = vec![0; 8].into();
        g.players[p].hand = vec![0, 5, 5, 5];
    }
    put(&mut g, 1, 4);
    g.players[0].life = 10; // (the opponent such a spell picks)
    // (Removal too: not the likeliest winner's creature, but the first of equals.)
    g.players[1].ai_flags = ai::exp::REMOVAL_LAST;
    g.players[0].hand.push(1);
    g.players[1].hand = vec![3];
    let log: Log = Default::default();
    let l = log.clone();
    human(&mut g, move |ask, _| match ask {
        Ask::Pick { prompt, options, .. } if prompt.contains("Bolt Bend") => {
            l.borrow_mut().push(options.join(", "));
            Answer::Pick(if yes { vec![0] } else { vec![] })
        }
        Ask::YesNo { prompt, .. } if prompt.contains("Bolt Bend") => {
            l.borrow_mut().push(prompt.clone());
            Answer::Yes(yes)
        }
        _ => Answer::Auto,
    });
    assert!(g.cast(1, Src::Hand(0), CastOpts { free: true, ..Default::default() }));
    g.run_pending();
    let asked = log.borrow().clone();
    (g, asked)
}

/// Bolt Bend is for "a single target": not offered when the spell has two; offered for a
/// small creature too, and never at the permanent whose "other target" it is.
#[test]
fn bolt_bend_is_for_a_single_target() {
    let asked = |name: &str| bend_against(name, false).1;
    // One target, a 2/2: asked, and the new target may be the caster's.
    assert_eq!(asked("Hero's Downfall"), ["Hero in Training 2/2 (P1), Hero in Training 2/2 (P2)"]);
    // Two targets: a player and a creature, a permanent and a player, two creatures.
    for name in ["Cloak and Dagger, Entwined", "Twisted Fates", "Trickster's Stratagem"] {
        assert_eq!(asked(name), Vec::<String>::new(), "{name}");
    }
    // "One other target nonland permanent": not the enchantment itself.
    let plan = asked("Plan for All Outcomes");
    assert!(!plan.is_empty() && plan.iter().all(|o| !o.contains("Plan")), "{plan:?}");
}

/// A player targeted once answers once, and all of the spell follows its new target; the new
/// target has become the target.
#[test]
fn bolt_bend_moves_the_whole_spell() {
    // Stinging Vitriol: 2 damage to target opponent, then that player discards.
    let (g, asked) = bend_against("Stinging Vitriol", true);
    let state = |g: &Game| [0, 2].map(|p| (g.players[p].life, g.players[p].hand.len()));
    assert_eq!((state(&g), asked.len()), ([(10, 4), (38, 3)], 1), "{asked:?}");
    let (g, asked) = bend_against("Stinging Vitriol", false);
    assert_eq!((state(&g), asked.len()), ([(8, 4), (40, 4)], 1), "{asked:?}");
    // HYDRA Infiltration's trigger: the Watcher sees player 0, then player 2.
    let (g, asked) = bend_against("HYDRA Infiltration", true);
    assert_eq!((state(&g), asked.len()), ([(10, 4), (40, 2)], 1), "{asked:?}");
    assert_eq!(g.players[1].hand.len(), 2);
    let (g, _) = bend_against("HYDRA Infiltration", false);
    assert_eq!((state(&g), g.players[1].hand.len()), ([(10, 3), (40, 4)], 1));
}

/// Player 1 casts `name`, for free, at player 0's Hero in Training (or, `face`, at player 0),
/// who holds Bolt Bend with a Ghalta out; `pick`: which new target the person takes (none:
/// keeps the card), or None for a bot. Returns the game, player 0's Hero, and the options
/// offered.
fn burn_against(name: &str, face: bool, pick: Option<&'static str>) -> (Game<'static>, u32, Vec<String>) {
    let db = db();
    let spare = |n: &str| db.get(n).unwrap().clone();
    let made = |text: &str| card(name, "{R}", "Instant", text, None);
    let cards = match name {
        "Zap" => made("Zap deals 3 damage to any target."),
        "Nick" => made("Nick deals 2 damage to any target."),
        "Twain" => made("Target opponent discards a card. Destroy target creature."),
        _ => spare(name),
    };
    let d: &'static _ = Box::leak(Box::new(prep(&[
        Card::basic_land("Mountain", 'R'),
        spare("Bolt Bend"),
        card("Prize", "{3}{G}", "Creature — Bear", "Trample", Some(("5", "3"))),
        cards,
        card("Watcher", "{1}", "Artifact", "Whenever a player or permanent becomes the target of an ability you control, draw a card.", None),
        card("Veiled", "{1}{G}", "Creature — Bear", "Hexproof", Some(("4", "4"))),
    ])));
    let mut g = game(&[d, d, d]);
    g.active = 1;
    for _ in 0..4 {
        put(&mut g, 0, 0);
    }
    let hero = if face { u32::MAX } else { put(&mut g, 0, 2) };
    if !face {
        put(&mut g, 1, 2);
    }
    put(&mut g, 2, 5);
    for p in 0..3 {
        g.players[p].library = vec![0; 8].into();
        g.players[p].hand.clear();
    }
    g.players[0].life = if face { 2 } else { 40 };
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![3];
    if name == "Twain" {
        g.players[0].hand = vec![1, 0, 0];
        g.players[2].hand = vec![0];
    }
    let log: Log = Default::default();
    if let Some(pick) = pick {
        let l = log.clone();
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, .. } if prompt.contains("Bolt Bend") => {
                l.borrow_mut().push(options.join(", "));
                let k = options.iter().position(|o| !pick.is_empty() && o.contains(pick));
                Answer::Pick(k.into_iter().collect())
            }
            Ask::YesNo { prompt, .. } if prompt.contains("Bolt Bend") => {
                l.borrow_mut().push(prompt.clone());
                Answer::Yes(!pick.is_empty())
            }
            _ => Answer::Auto,
        });
    }
    g.focus = (!face).then_some(hero);
    assert!(g.cast(1, Src::Hand(0), CastOpts { free: true, ..Default::default() }));
    g.sba();
    let asked = log.borrow().clone();
    (g, hero, asked)
}

/// Bolt Bend answers a burn spell: "any target" may become any player or creature it could
/// have targeted, not a hexproof one of another player's.
#[test]
fn bolt_bend_answers_a_burn_spell() {
    let prizes = |g: &Game| [0, 1].map(|p| g.perms.iter().filter(|x| x.ctrl == p && x.card.is_some_and(|c| c.1 == 2)).count());
    let lives = |g: &Game| [0, 1, 2].map(|p| g.players[p].life);
    let (g, _, asked) = burn_against("Zap", false, Some("(P1)"));
    assert_eq!(asked, ["Prize 5/3 (P1), P0, P1, P2"]);
    assert_eq!((prizes(&g), lives(&g), g.players[0].hand.len()), ([1, 0], [40, 40, 40], 0));
    let (g, _, _) = burn_against("Zap", false, Some("P2"));
    assert_eq!((prizes(&g), lives(&g)), ([1, 1], [40, 40, 37]));
    let (g, _, asked) = burn_against("Zap", false, Some(""));
    assert_eq!((prizes(&g), g.players[0].hand.len(), asked.len()), ([0, 1], 1, 1));
    // A bot: the caster's creature. Not for damage its creature survives.
    let (g, _, _) = burn_against("Zap", false, None);
    assert_eq!((prizes(&g), g.players[0].hand.len()), ([1, 0], 0));
    let (g, _, _) = burn_against("Nick", false, None);
    assert_eq!((prizes(&g), g.players[0].hand.len()), ([1, 1], 1));
    // Its face: back at the caster (3 or more).
    let (g, _, asked) = burn_against("Zap", true, Some("P2"));
    assert_eq!((lives(&g), asked), ([2, 40, 37], vec!["P1, P2".to_string()]));
    let (g, _, _) = burn_against("Zap", true, None);
    assert_eq!((lives(&g), g.players[0].hand.len()), ([2, 37, 40], 0));
}

/// Bolt Bend answers a harmful Aura spell: it enters on the new target.
#[test]
fn bolt_bend_answers_an_aura() {
    let host = |g: &Game| {
        let aura = g.perms.iter().find(|x| x.card.is_some_and(|c| c.1 == 3)).unwrap();
        g.perms[g.idx(aura.attached.unwrap()).unwrap()].ctrl
    };
    let (g, _, asked) = burn_against("Pacifism", false, Some("(P1)"));
    assert_eq!((host(&g), g.players[0].hand.len(), asked), (1, 0, vec!["Prize 5/3 (P1)".to_string()]));
    let (g, _, _) = burn_against("Pacifism", false, Some(""));
    assert_eq!((host(&g), g.players[0].hand.len()), (0, 1));
    let (g, _, _) = burn_against("Pacifism", false, None);
    assert_eq!((host(&g), g.players[0].hand.len()), (1, 0));
}

/// Cloak and Dagger with no creature to exile targets only an opponent: a single target, so
/// Bolt Bend moves it, to any other opponent.
#[test]
fn bolt_bend_answers_cloak_and_dagger_at_a_player() {
    let hands = |g: &Game| [0, 2].map(|p| g.players[p].hand.len());
    let name = "Cloak and Dagger, Entwined";
    let (g, _, asked) = burn_against(name, true, Some("P2"));
    assert_eq!((hands(&g), asked), ([0, 0], vec!["P2".to_string()]));
}

/// ... and spells that only change a creature, or return all a player has, count as harmful.
#[test]
fn bolt_bend_answers_quieter_harm() {
    let (g, hero, asked) = burn_against("Multiply by Zero", false, Some("(P1)"));
    assert_eq!((g.idx(hero).is_some(), asked), (true, vec!["Prize 5/3 (P1)".to_string()]));
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 1 && x.card.is_some_and(|c| c.1 == 2)).count(), 0);
    let (g, _, asked) = burn_against("River's Rebuke", true, Some("P2"));
    assert_eq!((g.players[2].hand.len(), asked), (1, vec!["P1, P2".to_string()]));
}

/// Two targets, one of them a player: not "a single target", for the person or for a bot.
#[test]
fn bolt_bend_never_answers_a_player_and_a_creature() {
    for pick in [Some("P2"), None] {
        let (g, hero, asked) = burn_against("Twain", false, pick);
        assert_eq!((asked.len(), g.idx(hero)), (0, None), "{pick:?}");
        assert_eq!([0, 2].map(|p| g.players[p].hand.len()), [2, 1], "{pick:?}");
    }
}

/// A table of three for one more look at Bolt Bend: `cards` are in play for the players named
/// with them, player 0 has `life` and holds Bolt Bend with four Mountains out, and player 1,
/// who has three lands of each kind, casts `spell` (a permanent spell's trigger is what
/// targets) at the first card of player 0's, if any. `pick`: as in `burn_against`. Returns the
/// game, the ids of `cards` and what the person was offered.
fn bend_table(
    spell: Card,
    life: i16,
    cards: &[(usize, Card)],
    pick: Option<&'static str>,
) -> (Game<'static>, Vec<u32>, Vec<String>) {
    let db = db();
    let mut all: Vec<Card> = [("Mountain", 'R'), ("Swamp", 'B'), ("Island", 'U'), ("Plains", 'W'), ("Forest", 'G')]
        .map(|(n, c)| Card::basic_land(n, c))
        .into();
    all.push(db.get("Bolt Bend").unwrap().clone());
    all.push(spell);
    all.extend(cards.iter().map(|c| c.1.clone()));
    let d: &'static _ = Box::leak(Box::new(prep(&all)));
    let mut g = game(&[d, d, d]);
    g.active = 1;
    for p in 0..3 {
        g.players[p].library = vec![0; 8].into();
        g.players[p].hand.clear();
    }
    for _ in 0..4 {
        put(&mut g, 0, 0);
    }
    for l in 0..15 {
        put(&mut g, 1, l / 3);
    }
    let ids: Vec<u32> = cards.iter().enumerate().map(|(k, c)| put(&mut g, c.0, 7 + k as u16)).collect();
    g.players[0].life = life as _;
    g.players[0].hand = vec![5];
    g.players[1].hand = vec![6];
    let log: Log = Default::default();
    if let Some(pick) = pick {
        let l = log.clone();
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, .. } if prompt.contains("Bolt Bend") => {
                l.borrow_mut().push(options.join(", "));
                let k = options.iter().position(|o| !pick.is_empty() && o.contains(pick));
                Answer::Pick(k.into_iter().collect())
            }
            _ => Answer::Auto,
        });
    }
    g.focus = cards.iter().position(|c| c.0 == 0).map(|k| ids[k]);
    g.log = Some(Vec::new());
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    g.run_pending();
    g.sba();
    let asked = log.borrow().clone();
    (g, ids, asked)
}

fn zapper(text: &str) -> Card {
    card("Zapper", "{1}{R}", "Instant", text, None)
}

fn beast(name: &str, text: &str, size: &str) -> Card {
    card(name, "{3}{G}", "Creature — Beast", text, Some((size, size)))
}

/// Two damage to the face is worth Bolt Bend when it would kill.
#[test]
fn a_bot_bends_a_small_burn_that_would_kill_it() {
    let zap = || zapper("Zapper deals 2 damage to any target.");
    let (g, _, _) = bend_table(zap(), 2, &[], None);
    assert_eq!((g.players[0].life, g.players[1].life, g.players[0].hand.len()), (2, 38, 0));
    let (g, _, _) = bend_table(zap(), 3, &[], None);
    assert_eq!((g.players[0].life, g.players[1].life, g.players[0].hand.len()), (1, 40, 1));
}

/// Damage its creature survives isn't worth Bolt Bend; one more and it is.
#[test]
fn a_bot_bends_only_what_kills_its_creature() {
    for (n, kept) in [(5, true), (6, false)] {
        let zap = zapper(&format!("Zapper deals {n} damage to target creature."));
        let table = [(0, beast("Mine", "Trample", "6")), (1, beast("Hers", "Trample", "6"))];
        let (g, ids, _) = bend_table(zap, 40, &table, None);
        assert!(g.idx(ids[0]).is_some());
        assert_eq!((g.idx(ids[1]).is_some(), g.players[0].hand.len()), (kept, kept as usize), "{n}");
    }
}

/// "Target player or planeswalker", and damage that could have been divided: every legal
/// target is offered, and no other.
#[test]
fn bolt_bend_offers_planeswalkers_and_divided_targets() {
    let db = db();
    let table = [
        (2, db.get("Ajani, Caller of the Pride").unwrap().clone()),
        (2, beast("Cub", "", "4")),
    ];
    let charm = || db.get("Viashino Pyromancer").unwrap().clone();
    let (g, ids, asked) = bend_table(charm(), 2, &table, Some("Ajani"));
    assert!(asked[0].contains("Ajani") && asked[0].ends_with("P1, P2") && !asked[0].contains("Cub"), "{asked:?}");
    let hit = perm(&g, ids[0]).loyalty;
    assert_eq!(g.players[0].life, 2);
    let (g, ids, _) = bend_table(charm(), 2, &table, Some(""));
    assert_eq!((g.players[0].alive, perm(&g, ids[0]).loyalty), (false, hit + 2));
    let gandalf = db.get("Gandalf, Spark Starter").unwrap().clone();
    let (_, _, asked) = bend_table(gandalf, 3, &table[..0], Some(""));
    assert!(asked[0].contains("Gandalf") && asked[0].ends_with("P1, P2"), "{asked:?}");
}

/// The new target's ward: its spell is countered unless its controller pays, for a removal
/// spell, burn and an Aura; a spell that can't be countered resolves all the same.
#[test]
fn the_new_targets_ward_is_paid_or_the_spell_countered() {
    let db = db();
    let table = |cost: &str| {
        let ward = format!("Ward {{{cost}}}");
        [(0, beast("Mine", "Trample", "6")), (2, beast("Warded", &ward, "5"))]
    };
    let spells = [
        (db.get("Hero's Downfall").unwrap().clone(), false),
        (zapper("Zapper deals 6 damage to target creature."), false),
        // (Sphinx of the Final Word: its controller's can't be countered.)
        (db.get("Hero's Downfall").unwrap().clone(), true),
    ];
    for (spell, sure) in spells {
        for (cost, paid) in [("1", true), ("30", false)] {
            let mut on = table(cost).to_vec();
            if sure {
                on.push((1, db.get("Sphinx of the Final Word").unwrap().clone()));
            }
            let (g, ids, _) = bend_table(spell.clone(), 40, &on, Some("Warded"));
            let there = [0, 1].map(|k| g.idx(ids[k]).is_some());
            assert_eq!(there, [true, !(paid || sure)], "{} {cost}: {:#?}", spell.oracle_text, g.log);
            assert_eq!(g.players[1].graveyard.len(), 1, "{}", spell.oracle_text);
        }
    }
    let pacifism = db.get("Pacifism").unwrap();
    for (cost, there) in [("1", 1), ("30", 0)] {
        let (g, ids, _) = bend_table(pacifism.clone(), 40, &table(cost), Some("Warded"));
        assert_eq!(g.perms.iter().filter(|x| x.attached == Some(ids[1])).count(), there, "{cost}");
        assert_eq!(g.perms.iter().filter(|x| x.attached == Some(ids[0])).count(), 0, "{cost}");
    }
}

/// What a redirected spell may not hit, and what still has to happen.
#[test]
fn bolt_bend_keeps_to_the_rules_of_the_spell() {
    let db = db();
    // A player with hexproof isn't offered.
    let veil = card("Veil", "{W}", "Enchantment", "You have hexproof.", None);
    let bolt = || zapper("Zapper deals 3 damage to target player.");
    let (_, _, asked) = bend_table(bolt(), 5, &[(2, veil)], Some(""));
    assert_eq!(asked, ["P1"]);
    // "... that player controls": only the same player's.
    let one_each = zapper("For each opponent, destroy up to one target creature that player controls.");
    let mine = || (0, beast("Mine", "Trample", "6"));
    let (_, _, asked) = bend_table(
        one_each,
        40,
        // (Player 1's bot can't pay Far's ward, so it targets nothing of player 2's.)
        &[mine(), (0, beast("Runt", "", "1")), (2, beast("Far", "Ward {30}", "4"))],
        Some(""),
    );
    assert_eq!(asked, ["Runt 1/1 (P0)"]);
    // A reflexive ability ("when you do") is asked about too.
    let kill = card(
        "Reaper",
        "{1}{B}",
        "Creature — Rat",
        "When Reaper enters, you may sacrifice another creature. When you do, Reaper deals 9 damage to target creature an opponent controls.",
        Some(("1", "1")),
    );
    let (g, ids, asked) =
        bend_table(kill, 40, &[mine(), (1, beast("Food", "", "1")), (2, beast("Theirs", "", "4"))], Some("Theirs"));
    assert_eq!(asked, ["Theirs 4/4 (P2)"], "{:#?}", g.log);
    assert_eq!([0, 2].map(|k| g.idx(ids[k]).is_some()), [true, false]);
    // The new host of an Aura has become the target of a spell.
    let jumpy = beast("Jumpy", "Whenever Jumpy becomes the target of a spell or ability, you gain 5 life.", "4");
    let pacifism = db.get("Pacifism").unwrap().clone();
    let (g, _, _) = bend_table(pacifism, 40, &[mine(), (2, jumpy)], Some("Jumpy"));
    assert_eq!(g.players[2].life, 45);
}

/// An Aura that helps isn't answered, though an opponent put it on the bot's creature.
#[test]
fn a_bot_keeps_an_opponents_helpful_aura() {
    for (text, on) in [("gets +3/+3", 0), ("can't attack or block", 1)] {
        let aura = card(
            "Mantle",
            "{1}{W}",
            "Enchantment — Aura",
            &format!("Enchant creature\nEnchanted creature {text}."),
            None,
        );
        let d: &'static _ = Box::leak(Box::new(prep(&[
            Card::basic_land("Mountain", 'R'),
            db().get("Bolt Bend").unwrap().clone(),
            beast("Mine", "Trample", "6"),
            beast("Hers", "Trample", "5"),
            aura,
        ])));
        let mut g = game(&[d, d, d]);
        g.active = 1;
        for _ in 0..4 {
            put(&mut g, 0, 0);
        }
        let ids = [put(&mut g, 0, 2), put(&mut g, 1, 3)];
        for p in 0..3 {
            g.players[p].library = vec![0; 8].into();
            g.players[p].hand.clear();
        }
        g.players[0].hand = vec![1];
        g.players[1].hand = vec![4];
        let io = FnIo::new(|ask: &Ask, _: &GameView| match ask {
            Ask::Pick { options, .. } => match options.iter().position(|o| o.contains("Mine")) {
                Some(k) => Answer::Pick(vec![k]),
                None => Answer::Auto,
            },
            _ => Answer::Auto,
        });
        g.human = Some(Box::new(HumanLink::new(1, PlayOptions::default(), Box::new(io))));
        assert!(g.cast(1, Src::Hand(0), CastOpts { free: true, ..Default::default() }));
        g.sba();
        let host = g.perms.iter().find_map(|x| x.card.filter(|c| c.1 == 4).and(x.attached));
        assert_eq!((host, g.players[0].hand.len()), (Some(ids[on]), 1 - on), "{text}");
    }
}

/// Bolt Bend countered: the spell keeps its target.
#[test]
fn a_countered_bolt_bend_changes_nothing() {
    for counter in [false, true] {
        let spare = |n: &str| db().get(n).unwrap().clone();
        let d: &'static _ = Box::leak(Box::new(prep(&[
            Card::basic_land("Mountain", 'R'),
            Card::basic_land("Island", 'U'),
            spare("Bolt Bend"),
            spare("Counterspell"),
            zapper("Zapper deals 6 damage to target creature."),
            beast("Mine", "Trample", "6"),
            beast("Hers", "Trample", "5"),
        ])));
        let mut g = game(&[d, d, d]);
        g.active = 1;
        for _ in 0..4 {
            put(&mut g, 0, 0);
            put(&mut g, 1, 1);
        }
        let ids = [put(&mut g, 0, 5), put(&mut g, 1, 6)];
        for p in 0..3 {
            g.players[p].library = vec![0; 8].into();
            g.players[p].hand.clear();
        }
        g.players[0].hand = vec![2];
        g.players[1].hand = vec![4, 3];
        let io = FnIo::new(move |ask: &Ask, _: &GameView| match ask {
            Ask::YesNo { prompt, .. } if prompt.contains("Counterspell") => Answer::Yes(counter),
            Ask::Pick { prompt, options, .. } if prompt.contains("Counterspell") || options.iter().any(|o| o.contains("Counterspell")) => {
                Answer::Pick(options.iter().position(|o| o.contains("Counterspell")).filter(|_| counter).into_iter().collect())
            }
            Ask::Pick { options, .. } => match options.iter().position(|o| o.contains("Mine")) {
                Some(k) => Answer::Pick(vec![k]),
                None => Answer::Auto,
            },
            _ => Answer::Auto,
        });
        let asks = io.asks.clone();
        g.human = Some(Box::new(HumanLink::new(1, PlayOptions::default(), Box::new(io))));
        g.log = Some(Vec::new());
        assert!(g.cast(1, Src::Hand(0), CastOpts { free: true, ..Default::default() }));
        g.sba();
        let there = ids.map(|id| g.idx(id).is_some());
        assert_eq!(there, [!counter, counter], "{:#?} {:#?}", g.log, asks.borrow());
        assert_eq!([0, 1].map(|p| g.players[p].hand.len()), [0, 1 - counter as usize]);
    }
}

/// A spell that chooses as it resolves (no target announced), sent at a creature whose ward its
/// caster can't pay: none of it happens. (Paid: all of it does.)
#[test]
fn an_unannounced_spells_new_target_has_ward_too() {
    let zap = || zapper("Destroy target creature. Draw a card.");
    for (cost, paid) in [("1", true), ("30", false)] {
        let table = [
            (0, beast("Mine", "Trample", "6")),
            (2, beast("Warded", &format!("Ward {{{cost}}}"), "5")),
        ];
        let (g, ids, asked) = bend_table(zap(), 40, &table, Some("Warded"));
        assert_eq!(asked.len(), 1);
        assert_eq!([0, 1].map(|k| g.idx(ids[k]).is_some()), [true, !paid], "{cost}: {:#?}", g.log);
        assert_eq!(g.players[1].hand.len(), paid as usize, "{cost}: {:#?}", g.log);
    }
}

/// Damage to "target player or planeswalker" (Boros Charm, Viashino Pyromancer) is never
/// pointed at a creature: not offered to a person, not chosen by a bot.
#[test]
fn player_or_planeswalker_never_means_a_creature() {
    let db = db();
    let d = prep(&[
        db.get("Boros Charm").unwrap().clone(),
        db.get("Viashino Pyromancer").unwrap().clone(),
        db.get("Ajani, Caller of the Pride").unwrap().clone(),
        beast("Cub", "", "2"),
    ]);
    for (spell, damage) in [(0, 4), (1, 2)] {
        for person in [true, false] {
            for walker in [true, false] {
                let mut g = game(&[&d, &d]);
                g.active = 0;
                let cub = put(&mut g, 1, 3);
                let ajani = walker.then(|| put(&mut g, 1, 2));
                if let Some(a) = ajani {
                    let i = g.idx(a).unwrap();
                    g.perms[i].loyalty = 9;
                }
                g.players[1].life = 40;
                let seen: Log = Default::default();
                let s = seen.clone();
                if person {
                    human(&mut g, move |ask, _| match ask {
                        Ask::Pick { prompt, options, .. } if prompt.contains("damage - choose") => {
                            s.borrow_mut().push(options.join(", "));
                            Answer::Pick(vec![options.iter().position(|o| o.contains("Ajani")).unwrap_or(0)])
                        }
                        Ask::Pick { options, .. } => {
                            let k = options.iter().position(|o| o.to_lowercase().contains("damage")).unwrap_or(0);
                            Answer::Pick(vec![k])
                        }
                        _ => Answer::Auto,
                    });
                }
                g.players[0].hand = vec![spell];
                assert!(g.cast(0, Src::Hand(0), CastOpts { free: true, ..Default::default() }));
                g.run_pending();
                g.sba();
                let hit = (40 - g.players[1].life) + ajani.map_or(0, |a| 9 - perm(&g, a).loyalty as i32);
                assert_eq!((hit, perm(&g, cub).damage), (damage, 0), "{spell} {person} {walker}");
                if person {
                    let asked = seen.borrow().join("; ");
                    assert!(asked.contains("P1 (") && !asked.contains("Cub"), "{asked}");
                    assert_eq!(asked.contains("Ajani"), walker, "{asked}");
                    assert_eq!(g.players[1].life < 40, !walker);
                }
            }
        }
    }
}

/// Burglar's Plot exchanges any two nonland permanents that share a type: two opponents'
/// too, not one with hexproof, and nothing happens with two of one player's (CR 701.12b).
#[test]
fn burglars_plot_takes_any_two_permanents() {
    let db = db();
    let d = prep(&[
        db.get("Bilbo, Luckwearer").unwrap().clone(),
        beast("Ape", "", "2"),
        beast("Bat", "", "6"),
        beast("Ghost", "Hexproof", "5"),
        db.get("Mind Stone").unwrap().clone(),
        beast("Cub", "", "1"),
    ]);
    // The exchange of `first` and `second`, with `stolen` (player 1's Ape) ours for the turn:
    // who controls the Ape, the Bat and our Cub (if any), and what was offered.
    let play = |ours: bool, stolen: bool, first: &'static str, second: &'static str| {
        let mut g = game(&[&d, &d, &d]);
        g.active = 0;
        let mut ids = vec![put(&mut g, 1, 1), put(&mut g, 2, 2)];
        put(&mut g, 2, 3);
        put(&mut g, 1, 4);
        if ours {
            ids.push(put(&mut g, 0, 5));
        }
        if stolen {
            let i = g.idx(ids[0]).unwrap();
            g.gain_control(i, 0, state::ControlEnds::Cleanup { player: None, skip: false });
        }
        let seen: Log = Default::default();
        let s = seen.clone();
        human(&mut g, move |ask, _| match ask {
            Ask::Pick { prompt, options, .. } if prompt.contains("xchange") => {
                let want = if s.borrow().is_empty() { first } else { second };
                s.borrow_mut().push(options.join(", "));
                Answer::Pick(vec![option(options, want)])
            }
            _ => Answer::Auto,
        });
        g.players[0].hand = vec![0];
        assert!(g.cast(0, Src::Hand(0), CastOpts { free: true, back: true, ..Default::default() }));
        g.sba();
        g.cleanup(0);
        let who: Vec<u8> = ids.iter().map(|&id| perm(&g, id).ctrl).collect();
        let asked = seen.borrow().clone();
        (who, asked)
    };
    let (who, asked) = play(false, false, "Ape", "Bat");
    assert_eq!(who, [2, 1]);
    // (The hexproof Ghost and the lone artifact aren't offered.)
    assert_eq!(asked, ["Ape 2/2 (P1), Bat 6/6 (P2)", "Bat 6/6 (P2)"]);
    assert_eq!(play(true, false, "Bat", "Cub").0, [1, 0, 2], "theirs first");
    // Both ours as it resolves: nothing happens, and the Ape goes home at end of turn.
    assert_eq!(play(true, true, "Ape", "Cub").0, [1, 2, 0]);
}

/// Garruk, Veiled Butcher's "+2: up to one target creature gets -4/-1" may target the
/// caster's own creature; the bot never chooses that.
#[test]
fn garruks_plus_two_may_target_your_own_creature() {
    let db = db();
    let d = prep(&[
        db.get("Garruk, Veiled Butcher").unwrap().clone(),
        beast("Mine", "", "6"),
        beast("Yours", "", "5"),
    ]);
    for (person, theirs) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let mine = put(&mut g, 0, 1);
        let yours = theirs.then(|| put(&mut g, 1, 2));
        let garruk = put(&mut g, 0, 0);
        let asks = person.then(|| {
            human(&mut g, |ask, _| match ask {
                Ask::Pick { options, .. } => Answer::Pick(vec![option(options, "Mine")]),
                _ => Answer::Auto,
            })
        });
        let plus = super::tests::ability_of(&g, garruk, |a| a.trig == Trig::Loyalty(2));
        assert!(g.activate(0, garruk, plus));
        let small = |id: u32| perm(&g, id).p;
        assert_eq!(small(mine), if person { 2 } else { 6 });
        assert_eq!(yours.map(small), theirs.then_some(if person { 5 } else { 1 }));
        if let Some(asks) = asks {
            let asks = asks.borrow();
            let Some(Ask::Pick { options, suggested, .. }) = asks.iter().find(|a| matches!(a, Ask::Pick { .. })) else {
                panic!("not asked");
            };
            assert_eq!(options.len(), 1 + theirs as usize);
            // (Suggested: theirs, or nobody.)
            assert_eq!(*suggested, if theirs { vec![option(options, "Yours")] } else { vec![] });
        }
    }
}

/// A creature whose ward the caster can't pay is a legal target (CR 702.21a): the player at
/// the table may cast a spell at it, and the ward counters it. A bot keeps the card, and
/// hexproof still leaves nothing to target.
#[test]
fn a_ward_too_dear_is_still_a_legal_target() {
    let d = prep(&[
        card("Doom", "{B}", "Instant", "Destroy target creature an opponent controls.", None),
        beast("Sentry", "Ward {9}", "4"),
        beast("Ghost", "Hexproof", "4"),
        Card::basic_land("Swamp", 'B'),
    ]);
    for (person, there, cast) in [(true, 1, true), (false, 1, false), (true, 2, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        put(&mut g, 0, 3);
        let id = put(&mut g, 1, there);
        g.players[0].hand = vec![0];
        if person {
            human(&mut g, |ask, _| match ask {
                Ask::Pick { options, .. } => Answer::Pick(vec![option(options, "Sentry")]),
                _ => Answer::Auto,
            });
        }
        g.log = Some(Vec::new());
        assert_eq!(g.free_cast_legal(0, (0, 0)), cast, "{person} {there}");
        if cast {
            assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
            g.sba();
            assert!(g.log.as_ref().unwrap().iter().any(|l| l.contains("targets Sentry")), "{:#?}", g.log);
            assert_eq!(g.players[0].graveyard, [0]);
        }
        assert!(g.idx(id).is_some(), "{person} {there}");
    }
}

/// A person may give up their commander to "sacrifice another creature"; a bot doesn't. It goes
/// to a graveyard and from there to the command zone (CR 903.9a).
#[test]
fn a_person_may_sacrifice_their_commander_to_a_cost() {
    let d = prep(&[
        beast("Altar", "Sacrifice another creature: You gain 3 life.", "1"),
        beast("Boss", "", "6"),
    ]);
    for person in [true, false] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let altar = put(&mut g, 0, 0);
        let boss = put(&mut g, 0, 1);
        let i = g.idx(boss).unwrap();
        g.perms[i].commander = 1;
        if person {
            human(&mut g, |ask, _| match ask {
                Ask::Pick { options, .. } => Answer::Pick(vec![option(options, "Boss")]),
                Ask::YesNo { .. } => Answer::Yes(true),
                _ => Answer::Auto,
            });
        }
        let life = g.players[0].life;
        assert_eq!(g.activate(0, altar, 0), person);
        g.sba();
        assert_eq!(g.idx(boss).is_none(), person);
        assert_eq!(g.players[0].command.len(), person as usize);
        assert_eq!(g.players[0].life - life, 3 * person as i32);
    }
}
