//! Star Trek cards whose text the simulator reads with what it already had: each against its
//! printed text, in play.

use super::compile::Phase;
use super::league_cards_tests::*;
use super::priority::Step;
use super::tests::*;
use super::trk_tests::deck;
use super::*;

thread_local! {
    /// The modes the next modal spells and abilities choose, one entry each (by place).
    static MODES: std::cell::RefCell<Vec<Vec<usize>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The modes a test asked for, for the next modal ability.
pub(super) fn asked_modes() -> Option<Vec<usize>> {
    MODES.with(|m| {
        let mut m = m.borrow_mut();
        (!m.is_empty()).then(|| m.remove(0))
    })
}

/// The next modal ability chooses mode `m`.
pub(super) fn mode(m: usize) {
    MODES.with(|v| *v.borrow_mut() = vec![vec![m]]);
}

fn plain() -> CastOpts {
    CastOpts::default()
}

fn phase(g: &mut Game, p: usize, phase: Phase) {
    g.phase_triggers(p, phase);
    g.run_pending();
    g.sba();
}

fn library(g: &mut Game, p: usize, top_last: &[u16]) {
    g.players[p].library = top_last.to_vec().into();
}

/// The place of the card whose name starts so in a deck of `names`.
fn at(names: &[&str], name: &str) -> u16 {
    7 + names.iter().position(|n| n.starts_with(name)).unwrap_or_else(|| panic!("{name}")) as u16
}

fn has(g: &Game, id: u32, kw: u32) -> bool {
    perm(g, id).has(kw)
}

fn toks(g: &Game, p: usize, t: Tok) -> usize {
    g.perms.iter().filter(|x| x.ctrl as usize == p && x.tok == t).count()
}

pub(super) fn set(g: &mut Game, id: u32, f: impl Fn(&mut Perm)) {
    let i = g.idx(id).unwrap();
    f(&mut g.perms[i]);
    g.recalc();
}

/// Player 0's `n` cards on top are looked at and, being lands no one needs, binned: a surveil.
fn surveils(g: &mut Game, n: usize, f: impl FnOnce(&mut Game)) {
    for land in (0..5).cycle().take(15) {
        put(g, 0, land);
    }
    library(g, 0, &[0; 20]);
    let before = g.players[0].graveyard.len();
    f(g);
    let gone = 20 - g.players[0].library.len();
    let binned = g.players[0].graveyard.iter().skip(before).filter(|&&c| c == 0).count();
    assert!(binned == n && gone == n, "surveil {n}: {gone} left, {binned} binned: {:?}", g.log);
}

/// Player 0 attacks player 1, who doesn't block, with everything able to.
fn attack(g: &mut Game) {
    for x in g.perms.iter_mut() {
        x.sick = false;
        x.tapped = false;
    }
    g.players[1].life = 40;
    g.combat(0);
    g.run_pending();
    g.sba();
}

/// Checks one card after the other and tells every one that fails, not just the first.
#[derive(Default)]
struct Cards(Vec<String>);

impl Cards {
    fn check(&mut self, name: &str, f: impl FnOnce()) {
        if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
            let why = e.downcast_ref::<String>().cloned();
            let why = why.or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            self.0.push(format!("{name}: {}", why.unwrap_or_default()));
        }
    }

    #[track_caller]
    fn done(self) {
        assert!(self.0.is_empty(), "{} failed:\n{}", self.0.len(), self.0.join("\n"));
    }
}

#[test]
fn borg_that_help_artifact_creatures() {
    let names = [
        "Assault Drone",
        "Command Subadjunct",
        "Locutus, the One Who Speaks",
        "Primary Unimatrix Adjunct",
        "Organic Avulsion Unit",
        "Death Is Irrelevant",
        "Tenacious Drone",
        "Assembly Specialist",
        "Collective Drone",
        "Collation Trimatrix",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let mut cards = Cards::default();
    cards.check("What each gives its controller's artifact creatures", || {
        // (What each gives its controller's artifact creatures, itself included; no one else.)
        for (who, power, tough, kw) in [
            ("Assault", 1, 0, 0),
            ("Command", 0, 0, VIGILANCE),
            ("Locutus", 1, 1, 0),
            ("Primary", 0, 0, DOUBLE_STRIKE),
            ("Death", 0, 0, INDESTRUCTIBLE),
        ] {
            let mut g = table(&d, 0);
            let (borg, theirs, cub) = (put(&mut g, 0, n("Tenacious")), put(&mut g, 1, n("Tenacious")), put(&mut g, 0, CUB));
            let lord = put(&mut g, 0, n(who));
            assert_eq!(pt(&g, borg), (2 + power, 1 + tough), "{who}");
            assert_eq!((pt(&g, theirs), pt(&g, cub)), ((2, 1), (2, 2)), "{who}");
            if kw != 0 {
                assert_eq!([borg, theirs, cub].map(|x| has(&g, x, kw)), [true, false, false], "{who}");
                assert_eq!(has(&g, lord, kw), who != "Death", "{who}");
            }
            kill(&mut g, lord);
            g.recalc();
            assert_eq!((pt(&g, borg), kw != 0 && has(&g, borg, kw)), ((2, 1), false), "{who}");
        }
    });
    cards.check("Locutus from the hand", || {
        // Locutus from the hand: 2 damage and 2 life.
        let mut g = table(&d, 1);
        let theirs = put(&mut g, 1, CUB);
        g.players[0].hand = vec![n("Locutus")];
        let k = ability(&d, n("Locutus"), "discard ~");
        assert!(g.activate_from_hand(0, 0, k), "{:?}", g.log);
        g.run_pending();
        g.sba();
        assert_eq!((g.idx(theirs), life(&g, 0)), (None, 2));
        assert_eq!(g.players[0].graveyard, [n("Locutus")]);
    });
    cards.check("Organic Avulsion Unit", || {
        // Organic Avulsion Unit: menace for the turn.
        let mut g = table(&d, 1);
        let (u, cub) = (put(&mut g, 0, n("Organic")), put(&mut g, 0, CUB));
        act(&mut g, u, "gain menace");
        assert_eq!((has(&g, u, MENACE), has(&g, cub, MENACE)), (true, false));
        g.cleanup(0);
        g.recalc();
        assert!(!has(&g, u, MENACE));
    });
    cards.check("Assembly Specialist and Tenacious Drone", || {
        // Assembly Specialist and Tenacious Drone: a 1/1 artifact creature token.
        let mut g = table(&d, 0);
        put(&mut g, 0, n("Assembly"));
        let t = put(&mut g, 0, n("Tenacious"));
        assert_eq!(tokens(&g, 0), [(1, 1)]);
        kill(&mut g, t);
        assert_eq!(tokens(&g, 0), [(1, 1); 2]);
        for x in g.perms.iter().filter(|x| x.is_token()) {
            assert!(x.is(T_ARTIFACT) && x.is(T_CREATURE) && x.subtypes.iter().any(|s| s == "borg") && x.colors == 0, "{x:?}");
        }
        // (Collective Drone counts them: three, with itself.)
        let c = put(&mut g, 0, n("Collective"));
        put(&mut g, 0, CUB);
        put(&mut g, 1, n("Collective"));
        assert_eq!(pt(&g, c), (4, 2));
    });
    cards.check("Collation Trimatrix", || {
        // Collation Trimatrix: three artifact creatures tapped, summoning sick or not.
        let mut g = table(&d, 0);
        let c = put(&mut g, 0, n("Collation"));
        let (a, b) = (put(&mut g, 0, n("Tenacious")), put(&mut g, 0, CUB));
        let k = ability(&d, n("Collation"), "tap three");
        assert!(!g.activate(0, c, k), "a Cub is no artifact");
        set(&mut g, a, |x| x.sick = true);
        let e = put(&mut g, 0, n("Tenacious"));
        act(&mut g, c, "tap three");
        assert_eq!([a, b, c, e].map(|x| perm(&g, x).tapped), [true, false, true, true]);
        assert_eq!((drawn(&g, 0), life(&g, 0)), (1, -1));
    });
    cards.done();
}

#[test]
fn creatures_with_one_thing_to_do() {
    let names = [
        "Free Borg Revolutionaries",
        "Fugitive Listener",
        "Emergency Medical Hologram",
        "Interstellar Effigy",
        "Vexing Drone",
        "Cha'DIch Investigator",
        "Cloistered Telepath",
        "Silicate Surveyor",
        "Saru, Unthreatened",
        "Cold-Blooded Crew",
        "Ghost of Illyria",
        "Malfunctioning Holodeck",
        "Daniels, Temporal Agent",
        "Cybernetic Specialist",
        "Crystalline Entity",
        "Saavik, Stoic Student",
        "Khan, Despot by Design",
        "Miles O'Brien, Transporter Ops",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let mut cards = Cards::default();
    cards.check("Free Borg Revolutionaries", || {
        // Free Borg Revolutionaries: everyone +1/+1 this turn.
        let mut g = table(&d, 0);
        let (cub, theirs) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
        let f = put(&mut g, 0, n("Free"));
        assert_eq!([cub, f, theirs].map(|x| pt(&g, x)), [(3, 3), (5, 6), (2, 2)]);
        g.cleanup(0);
        g.recalc();
        assert_eq!(pt(&g, cub), (2, 2));
    });
    cards.check("Fugitive Listener", || {
        // Fugitive Listener.
        let mut g = table(&d, 0);
        g.players[1].hand = vec![0, 1];
        g.players[0].hand = vec![0, 1];
        put(&mut g, 0, n("Fugitive"));
        assert_eq!((g.players[1].hand.len(), g.players[0].hand.len()), (1, 2));
    });
    cards.check("Emergency Medical Hologram", || {
        // Emergency Medical Hologram.
        let mut g = table(&d, 0);
        let cub = put(&mut g, 0, CUB);
        let e = put(&mut g, 0, n("Emergency"));
        assert_eq!((perm(&g, cub).counters + perm(&g, e).counters, life(&g, 0)), (1, 1));
    });
    cards.check("Interstellar Effigy", || {
        // Interstellar Effigy: theirs, not ours.
        let mut g = table(&d, 0);
        let (cub, theirs) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
        put(&mut g, 0, n("Interstellar"));
        assert_eq!((g.idx(cub).is_some(), g.idx(theirs)), (true, None));
        assert_eq!(g.players[1].hand, [CUB]);
    });
    cards.check("Vexing Drone", || {
        // Vexing Drone.
        let mut g = table(&d, 0);
        let (cub, theirs) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
        put(&mut g, 0, n("Vexing"));
        assert_eq!((perm(&g, cub).tapped, perm(&g, theirs).tapped, perm(&g, theirs).stun), (false, true, 0));
    });
    cards.check("Cha'DIch Investigator", || {
        // Cha'DIch Investigator: a red 2/1 Klingon Warrior with haste.
        let mut g = table(&d, 0);
        put(&mut g, 0, n("Cha'DIch"));
        let t = g.perms.iter().find(|x| x.is_token()).unwrap();
        assert!(t.has(HASTE) && t.subtypes.iter().any(|s| s == "klingon") && t.subtypes.iter().any(|s| s == "warrior") && t.colors == 0b1000, "{t:?}");
        assert_eq!(tokens(&g, 0), [(2, 1)]);
    });
    cards.check("Cloistered Telepath", || {
        // Cloistered Telepath: one more card, one fewer; with flash.
        let mut g = table(&d, 0);
        g.players[0].hand = vec![0];
        library(&mut g, 0, &[RITE, CUB]);
        let t = put(&mut g, 0, n("Cloistered"));
        assert_eq!((g.players[0].hand.len(), g.players[0].graveyard.len(), g.players[0].library.len()), (1, 1, 1));
        assert!(has(&g, t, FLASH));
    });
    cards.check("Silicate Surveyor", || {
        // Silicate Surveyor: the top card, until the end of the next turn.
        let mut g = table(&d, 0);
        library(&mut g, 0, &[RITE, CUB]);
        let s = put(&mut g, 0, n("Silicate"));
        assert_eq!((g.players[0].exile.clone(), g.players[0].playable.len()), (vec![CUB], 1));
        assert!(has(&g, s, REACH));
    });
    cards.check("Saru", || {
        // Saru: another creature, only this turn.
        let mut g = table(&d, 0);
        let s = put(&mut g, 0, n("Saru"));
        assert!(!has(&g, s, HEXPROOF) && has(&g, s, FLASH), "another");
        let mut g = table(&d, 0);
        let cub = put(&mut g, 0, CUB);
        put(&mut g, 0, n("Saru"));
        assert!(has(&g, cub, HEXPROOF));
        g.cleanup(0);
        g.recalc();
        assert!(!has(&g, cub, HEXPROOF));
    });
    cards.check("Cold", || {
        // Cold-Blooded Crew: two counters; small creatures can't block it.
        let mut g = table(&d, 0);
        let crew = put(&mut g, 0, n("Cold"));
        assert_eq!(pt(&g, crew), (6, 6));
        let small = put(&mut g, 1, CUB);
        let big = token(&mut g, 1, 3);
        let can = |g: &Game, b| g.can_block(g.idx(b).unwrap(), g.idx(crew).unwrap());
        assert_eq!((can(&g, small), can(&g, big)), (false, true));
    });
    cards.check("Ghost of Illyria", || {
        // Ghost of Illyria: one other permanent of ours, back at the next end step.
        let mut g = table(&d, 0);
        let l = put(&mut g, 0, n("Fugitive"));
        let theirs = put(&mut g, 1, CUB);
        let ghost = put(&mut g, 0, n("Ghost"));
        assert!(has(&g, ghost, FLYING) && g.idx(theirs).is_some());
        if g.idx(l).is_none() {
            assert_eq!(count(&g, 0, n("Fugitive")), 0);
            g.run_delayed(Phase::End);
            g.run_pending();
            assert_eq!(count(&g, 0, n("Fugitive")), 1, "{:?}", g.log);
        } else {
            panic!("worth another discard: {:?}", g.log);
        }
    });
    cards.check("Malfunctioning Holodeck", || {
        // Malfunctioning Holodeck: until it leaves.
        let mut g = table(&d, 0);
        let theirs = put(&mut g, 1, CUB);
        let h = put(&mut g, 0, n("Malfunctioning"));
        assert!(g.idx(theirs).is_none());
        kill(&mut g, h);
        assert_eq!(count(&g, 1, CUB), 1);
    });
    cards.check("Daniels", || {
        // Daniels: a creature card back; he goes from the graveyard under the library for 2 life.
        let mut g = table(&d, 1);
        g.players[0].graveyard = vec![RITE, CUB];
        let dan = put(&mut g, 0, n("Daniels"));
        assert_eq!((g.players[0].hand.clone(), g.players[0].graveyard.clone()), (vec![CUB], vec![RITE]));
        let k = ability(&d, n("Daniels"), "bottom of your library");
        assert!(!g.activate(0, dan, k), "from the graveyard only");
        kill(&mut g, dan);
        let slot = g.players[0].graveyard.iter().position(|&c| c == n("Daniels")).unwrap();
        assert!(g.activate_from_graveyard(0, slot, k), "{:?}", g.log);
        g.run_pending();
        assert_eq!((life(&g, 0), g.players[0].graveyard.clone()), (2, vec![RITE]));
        assert_eq!(g.players[0].library[0], n("Daniels"));
    });
    cards.check("Cybernetic Specialist", || {
        // Cybernetic Specialist: surveil 1; a graveyard card to the bottom.
        let mut g = table(&d, 1);
        surveils(&mut g, 1, |g| {
            put(g, 0, n("Cybernetic"));
        });
        g.players[0].graveyard = vec![CUB];
        let s = g.perms.last().unwrap().id;
        act(&mut g, s, "bottom of your library");
        assert_eq!((g.players[0].graveyard.len(), g.players[0].library[0]), (0, CUB));
    });
    cards.check("Crystalline Entity", || {
        // Crystalline Entity: cast, all nonartifact creatures die; put, none does.
        for casts in [true, false] {
            let mut g = table(&d, 2);
            let (cub, theirs, art) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB), put(&mut g, 1, n("Free")));
            if casts {
                cast(&mut g, n("Crystalline"), plain());
            } else {
                put(&mut g, 0, n("Crystalline"));
            }
            assert_eq!([cub, theirs, art].map(|x| g.idx(x).is_some()), [!casts, !casts, true]);
            assert_eq!(count(&g, 0, n("Crystalline")), 1);
        }
    });
    cards.check("Saavik", || {
        // Saavik: as much damage as types among our creatures (Vulcan, Advisor, Bear: 3).
        let mut g = table(&d, 0);
        put(&mut g, 0, CUB);
        let (idle, att) = (put(&mut g, 1, CUB), token(&mut g, 1, 4));
        set(&mut g, att, |x| x.attacking = true);
        let s = put(&mut g, 0, n("Saavik"));
        assert_eq!((perm(&g, idle).damage, perm(&g, att).damage), (0, 3), "{:?}", g.log);
        assert!(has(&g, s, FLASH));
    });
    cards.check("Khan", || {
        // Khan: 1 to each opponent and each creature of theirs, none of ours.
        let mut g = table(&d, 0);
        let (cub, theirs) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
        let l1 = life(&g, 1);
        put(&mut g, 0, n("Khan"));
        assert_eq!((perm(&g, cub).damage, perm(&g, theirs).damage, life(&g, 1) - l1, life(&g, 0)), (0, 1, -1, 0));
    });
    cards.check("O'Brien", || {
        // O'Brien: another creature or artifact back to hand; a card at each end step it did.
        let mut g = table(&d, 0);
        let l = put(&mut g, 0, n("Vexing"));
        put(&mut g, 1, CUB);
        put(&mut g, 0, n("Miles"));
        let back = g.idx(l).is_none();
        phase(&mut g, 0, Phase::End);
        assert_eq!(drawn(&g, 0), back as usize, "{:?}", g.log);
        let mut g = table(&d, 0);
        let cub = put(&mut g, 0, CUB);
        let i = g.idx(cub).unwrap();
        g.leave(i, Zone::Hand, false);
        put(&mut g, 0, n("Miles"));
        phase(&mut g, 1, Phase::End);
        assert_eq!(drawn(&g, 0), 1, "each end step");
        g.cleanup(1);
        g.begin_turn_extra();
        phase(&mut g, 0, Phase::End);
        assert_eq!(drawn(&g, 0), 1, "not a turn later");
    });
    cards.done();
}

#[test]
fn creatures_and_lands_with_modes() {
    let names = [
        "Dominion Assault Force",
        "Emergency Holographic Crew",
        "Federation Field Medic",
        "Federation Probe",
        "Lore, Positronic Provocateur",
        "Commander Raffi Musiker",
        "Culber and Stamets, Star-Crossed",
        "D'Ghor Bloodletter",
        "Rogue Artificial Intelligence",
        "Tal Shiar Operative",
        "Subcommander T'Pol",
        "Captain James T. Kirk",
        "Federation Outpost",
        "Ni'Var Science Academy",
        "Q Continuum",
        "Quark's Bar",
        "The Unicomplex",
        "Warp Core",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let mut cards = Cards::default();
    // The surveil mode of each.
    for (who, m, k) in [
        ("Dominion", 1, 1),
        ("Emergency", 1, 2),
        ("Federation Probe", 1, 1),
        ("Lore", 1, 2),
        ("Rogue", 1, 2),
        ("Federation Outpost", 1, 1),
        ("Ni'Var", 1, 1),
        ("Q Cont", 1, 1),
        ("Quark's", 1, 1),
        ("The Unicomplex", 1, 1),
    ] {
        cards.check(who, || {
            let mut g = table(&d, 1);
            mode(m);
            surveils(&mut g, k, |g| {
                put(g, 0, n(who));
            });
        });
    }
    cards.check("the lands", || {
        for (who, color) in [("Federation Outpost", 1), ("Ni'Var", 2), ("The Unicomplex", 4), ("Quark's", 8), ("Q Cont", 16)] {
            // Untapped (and its trigger) only beside two other lands.
            for others in [1, 2] {
                let mut g = table(&d, 0);
                for _ in 0..others {
                    put(&mut g, 0, 0);
                }
                mode(1);
                let l = put(&mut g, 0, n(who));
                assert_eq!(perm(&g, l).tapped, others == 1, "{who}");
                assert_eq!(asked_modes().is_none(), others == 2, "{who}: only untapped");
                set(&mut g, l, |x| x.tapped = false);
                assert_eq!(mana(&g).last(), Some(&(color, 1)), "{who}");
            }
        }
        let lands = |who, m| {
            let mut g = table(&d, 1);
            let cub = put(&mut g, 0, CUB);
            g.players[0].graveyard = vec![CUB, RITE];
            mode(m);
            put(&mut g, 0, n(who));
            (g, cub)
        };
        assert_eq!(life(&lands("Federation Outpost", 0).0, 0), 2);
        let (g, cub) = lands("Ni'Var", 0);
        assert!(has(&g, cub, FLYING));
        let (mut g, cub) = lands("Q Cont", 0);
        assert_eq!((pt(&g, cub), has(&g, cub, VIGILANCE)), ((3, 3), true));
        g.cleanup(0);
        g.recalc();
        assert_eq!((pt(&g, cub), has(&g, cub, VIGILANCE)), ((2, 2), false));
        let (g, _) = lands("Quark's", 0);
        assert_eq!((life(&g, 0), life(&g, 1)), (0, -1));
        let (g, _) = lands("The Unicomplex", 0);
        assert_eq!((g.players[0].library.last(), g.players[0].graveyard.clone()), (Some(&CUB), vec![RITE]));
    });
    cards.check("Dominion Assault Force", || {
        let mut g = table(&d, 0);
        g.players[1].graveyard = vec![CUB];
        mode(0);
        let f = put(&mut g, 0, n("Dominion"));
        assert_eq!((g.players[1].graveyard.len(), g.players[1].exile.clone()), (0, vec![CUB]));
        assert!(has(&g, f, VIGILANCE));
    });
    cards.check("Emergency Holographic Crew", || {
        // A Spacecraft card (Warp Core is an artifact, not a Spacecraft).
        let names = ["Emergency Holographic Crew", "Enterprise NX-01", "Warp Core"];
        let d = deck(&names);
        let mut g = table(&d, 0);
        g.players[0].graveyard = vec![9, 8, CUB];
        mode(0);
        put(&mut g, 0, 7);
        assert_eq!((g.players[0].hand.clone(), g.players[0].graveyard.clone()), (vec![8], vec![9, CUB]));
    });
    cards.check("Federation Field Medic", || {
        let mut g = table(&d, 0);
        mode(0);
        let m = put(&mut g, 0, n("Federation Field"));
        assert_eq!((pt(&g, m), has(&g, m, VIGILANCE)), ((4, 3), true));
        let cub = put(&mut g, 0, CUB);
        set(&mut g, cub, |x| x.kw = 0);
        // The card: only with a counter on something.
        for counters in [0, 1] {
            let mut g = table(&d, 0);
            let cub = put(&mut g, 0, CUB);
            set(&mut g, cub, |x| x.stun = counters);
            mode(1);
            put(&mut g, 0, n("Federation Field"));
            assert_eq!(drawn(&g, 0), counters as usize);
        }
    });
    cards.check("Federation Probe", || {
        let mut g = table(&d, 0);
        mode(0);
        let p = put(&mut g, 0, n("Federation Probe"));
        assert_eq!((pt(&g, p), has(&g, p, FLYING)), ((2, 2), true));
        g.cleanup(0);
        g.recalc();
        assert_eq!(pt(&g, p), (1, 1));
    });
    cards.check("Lore", || {
        let mut g = table(&d, 0);
        mode(0);
        let l = put(&mut g, 0, n("Lore"));
        assert_eq!((pt(&g, l), has(&g, l, UNBLOCKABLE)), ((3, 3), true));
        g.cleanup(0);
        g.recalc();
        assert_eq!((pt(&g, l), has(&g, l, UNBLOCKABLE)), ((2, 3), false));
    });
    cards.check("Raffi", || {
        for grave in [vec![], vec![CUB]] {
            let mut g = table(&d, 0);
            g.players[1].graveyard = grave.clone();
            mode(0);
            put(&mut g, 0, n("Commander Raffi"));
            assert_eq!((life(&g, 0), g.players[1].graveyard.len(), g.players[1].exile.clone()), (2, 0, grave), "up to one");
        }
        let mut g = table(&d, 0);
        mode(1);
        put(&mut g, 0, n("Commander Raffi"));
        assert_eq!((life(&g, 0), toks(&g, 0, Tok::Clue)), (-2, 1));
    });
    cards.check("Culber and Stamets", || {
        let mut g = table(&d, 0);
        mode(0);
        let c = put(&mut g, 0, n("Culber"));
        assert_eq!(pt(&g, c), (4, 5));
        let mut g = table(&d, 0);
        mode(1);
        put(&mut g, 0, n("Culber"));
        assert_eq!(g.players[0].pool, 2, "{:?}", g.log);
    });
    cards.check("D'Ghor Bloodletter", || {
        let mut g = table(&d, 0);
        let (mine, theirs, big) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB), token(&mut g, 1, 1));
        mode(0);
        let b = put(&mut g, 0, n("D'Ghor"));
        assert_eq!([mine, theirs, b].map(|x| pt(&g, x)), [(1, 1), (1, 1), (2, 2)]);
        assert!(g.idx(big).is_none(), "0 toughness");
        g.cleanup(0);
        g.recalc();
        assert_eq!(pt(&g, mine), (2, 2));
        let mut g = table(&d, 0);
        put(&mut g, 0, CUB);
        put(&mut g, 1, CUB);
        mode(1);
        put(&mut g, 0, n("D'Ghor"));
        assert_eq!((count(&g, 0, CUB) + count(&g, 0, n("D'Ghor")), count(&g, 1, CUB)), (1, 0), "each player");
    });
    cards.check("Rogue Artificial Intelligence", || {
        let mut g = table(&d, 0);
        mode(0);
        put(&mut g, 0, n("Rogue"));
        assert_eq!(life(&g, 0), 3);
    });
    cards.check("Tal Shiar Operative", || {
        let mut g = table(&d, 1);
        let o = put(&mut g, 0, n("Tal Shiar"));
        surveils(&mut g, 1, |g| {
            mode(1);
            trigger(g, o, "attacks");
        });
        mode(0);
        trigger(&mut g, o, "attacks");
        assert!(has(&g, o, DEATHTOUCH));
        g.cleanup(0);
        g.recalc();
        assert!(!has(&g, o, DEATHTOUCH));
    });
    cards.check("Subcommander T'Pol", || {
        let mut g = table(&d, 0);
        let theirs = put(&mut g, 1, CUB);
        mode(1);
        put(&mut g, 0, n("Subcommander"));
        assert_eq!((perm(&g, theirs).tapped, perm(&g, theirs).stun), (true, 1));
    });
    cards.check("Kirk", || {
        // One mode with a card in hand; all of them with none.
        for hand in [1, 0] {
            let mut g = table(&d, 0);
            g.players[0].hand = vec![0; hand];
            let cub = put(&mut g, 0, CUB);
            let k = put(&mut g, 0, n("Captain James"));
            let officers = tokens(&g, 0).len();
            let up = pt(&g, cub).0 - 2;
            if hand == 1 {
                assert_eq!(officers + up as usize + drawn(&g, 0), 1, "{:?}", g.log);
            } else {
                assert!(officers == 1 && up == 1, "{:?}", g.log);
            }
            g.players[0].hand = vec![0];
            for m in 0..3 {
                g.cleanup(0);
                g.recalc();
                let (had, cards) = (tokens(&g, 0).len(), drawn(&g, 0));
                mode(m);
                trigger(&mut g, k, "enters or attacks");
                assert_eq!(
                    (tokens(&g, 0).len() - had, pt(&g, cub).0 - 2, drawn(&g, 0) - cards),
                    [(0, 0, 1), (1, 0, 0), (0, 1, 0)][m]
                );
            }
        }
    });
    cards.done();
}

#[test]
fn spells_with_modes() {
    let names = [
        "Encounter the Unknown",
        "Impossible Choice",
        "Make It So",
        "Perils of the Past",
        "Command Decision",
        "Consider the Prime Directive",
        "Resistance Is Futile",
        "Set Phasers to . . .",
        "Stray from History",
        "Test of Conviction",
        "Test of Courage",
        "Test of Identity",
        "Kobayashi Maru Scenario",
        "Tenacious Drone",
        "Enterprise NX-01",
        "Munitions Enthusiast",
        "Tricorder",
        "Free Borg Revolutionaries",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let (borg, ship, klingon) = (n("Tenacious"), n("Enterprise"), n("Munitions"));
    let mut cards = Cards::default();
    // Casts `who` with mode `m`, player 0 having a Cub and player 1 what `theirs` says.
    let play = |who: &str, m: usize, theirs: &[u16], set_up: &dyn Fn(&mut Game)| {
        let mut g = table(&d, 2);
        let cub = put(&mut g, 0, CUB);
        let theirs: Vec<u32> = theirs.iter().map(|&c| put(&mut g, 1, c)).collect();
        set_up(&mut g);
        mode(m);
        cast(&mut g, n(who), plain());
        (g, cub, theirs)
    };
    cards.check("Encounter the Unknown", || {
        let (g, ..) = play("Encounter", 0, &[], &|g| library(g, 0, &[RITE, CUB, 0]));
        assert_eq!((g.players[0].exile.len(), g.players[0].playable.len()), (2, 2));
        let (g, cub, t) = play("Encounter", 1, &[CUB], &|_| {});
        assert!(g.idx(cub).is_none() && g.idx(t[0]).is_none());
        assert_eq!((life(&g, 0), life(&g, 1)), (-2, -2), "each player");
    });
    cards.check("Impossible Choice", || {
        let (g, _, t) = play("Impossible", 0, &[CUB], &|_| {});
        assert!(g.idx(t[0]).is_none());
        assert_eq!((tokens(&g, 1), tokens(&g, 0)), (vec![(1, 1); 2], vec![]));
        assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.colors == 8 && x.subtypes == ["officer"]));
        let (g, ..) = play("Impossible", 1, &[], &|_| {});
        assert_eq!((drawn(&g, 0), life(&g, 0), life(&g, 1)), (2, -2, -2));
    });
    cards.check("Make It So", || {
        let (g, ..) = play("Make It", 1, &[], &|_| {});
        assert_eq!((drawn(&g, 0), tokens(&g, 0)), (2, vec![(1, 1)]));
        let mut g = table(&d, 2);
        let cub = put(&mut g, 0, CUB);
        set(&mut g, cub, |x| x.tapped = true);
        mode(0);
        cast(&mut g, n("Make It"), plain());
        assert_eq!((drawn(&g, 0), drawn(&g, 1)), (2, 0));
        assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), 4, "four lands and the Cub, one of them untapped");
    });
    cards.check("Perils of the Past", || {
        let (mut g, cub, _) = play("Perils", 0, &[], &|_| {});
        assert_eq!(pt(&g, cub), (5, 4));
        g.cleanup(0);
        g.recalc();
        assert_eq!(pt(&g, cub), (2, 2));
        let (g, _, t) = play("Perils", 1, &[CUB, n("Tricorder")], &|_| {});
        assert_eq!((g.idx(t[0]).is_some(), g.idx(t[1])), (true, None));
    });
    cards.check("Command Decision", || {
        let (g, _, t) = play("Command", 0, &[CUB, n("Free")], &|_| {});
        assert_eq!((g.idx(t[0]).is_some(), g.idx(t[1])), (true, None), "power 4 or greater");
        let (g, ..) = play("Command", 1, &[], &|_| {});
        assert_eq!(drawn(&g, 0), 1);
    });
    cards.check("Consider the Prime Directive", || {
        let (g, _, t) = play("Consider", 1, &[CUB], &|_| {});
        assert_eq!((perm(&g, t[0]).tapped, perm(&g, t[0]).stun, drawn(&g, 0)), (true, 1, 1));
        let mut g = table(&d, 1);
        mode(1);
        cast(&mut g, n("Consider"), plain());
        assert_eq!(drawn(&g, 0), 1, "up to one: no creature is no hindrance");
    });
    cards.check("Resistance Is Futile", || {
        let (g, _, t) = play("Resistance", 0, &[CUB, n("Free")], &|_| {});
        assert_eq!((g.idx(t[0]), g.idx(t[1]).is_some()), (None, true), "nonartifact");
        let (g, ..) = play("Resistance", 1, &[], &|g| g.players[0].graveyard = vec![CUB, borg, n("Free"), n("Tricorder")]);
        assert_eq!(count(&g, 0, borg), 1);
        assert_eq!(g.players[0].graveyard[..3], [CUB, n("Free"), n("Tricorder")]);
    });
    cards.check("Set Phasers", || {
        let (g, _, t) = play("Set Ph", 0, &[CUB], &|_| {});
        assert_eq!((perm(&g, t[0]).tapped, perm(&g, t[0]).stun), (true, 1));
        let (g, _, t) = play("Set Ph", 1, &[CUB, CUB], &|g| {
            let last = g.perms.len() - 1;
            g.perms[last].attacking = true;
        });
        assert_eq!((g.idx(t[0]).is_some(), g.idx(t[1])), (true, None), "the attacker");
    });
    cards.check("Stray from History", || {
        let (g, ..) = play("Stray", 0, &[], &|g| g.players[0].graveyard = vec![RITE, CUB, ship, n("Tricorder")]);
        let mut hand = g.players[0].hand.clone();
        hand.sort();
        assert_eq!(hand, [CUB, ship]);
        let (g, ..) = play("Stray", 1, &[], &|g| g.players[1].hand = vec![0, CUB, 1]);
        assert_eq!((g.players[1].hand.clone(), g.players[1].exile.clone()), (vec![0, 1], vec![CUB]));
        assert!(g.players[1].graveyard.is_empty(), "exiled, not discarded");
    });
    cards.check("Test of Conviction", || {
        let (g, cub, t) = play("Test of Conv", 0, &[CUB], &|_| {});
        assert_eq!((pt(&g, cub), pt(&g, t[0])), ((3, 3), (2, 2)));
        let (g, ..) = play("Test of Conv", 1, &[], &|_| {});
        assert_eq!((drawn(&g, 0), drawn(&g, 1)), (2, 1));
    });
    cards.check("Test of Courage", || {
        let (g, ..) = play("Test of Cour", 0, &[], &|g| g.players[1].graveyard = vec![CUB]);
        assert_eq!((life(&g, 0), g.players[1].exile.clone()), (2, vec![CUB]));
        let (g, _, t) = play("Test of Cour", 1, &[ship, n("Tricorder")], &|_| {});
        assert_eq!((g.idx(t[0]).is_some(), g.idx(t[1])), (true, None), "mana value 3 or less");
    });
    cards.check("Test of Identity", || {
        let mut g = table(&d, 1);
        let (cub, k) = (put(&mut g, 0, CUB), put(&mut g, 0, klingon));
        mode(0);
        cast(&mut g, n("Test of Id"), plain());
        assert_eq!((pt(&g, cub), pt(&g, k), has(&g, k, DOUBLE_STRIKE)), ((2, 2), (4, 3), true));
        g.cleanup(0);
        g.recalc();
        assert_eq!((pt(&g, k), has(&g, k, DOUBLE_STRIKE)), ((3, 2), false));
        for hand in [0, 1] {
            let mut g = table(&d, 1);
            g.players[0].hand = vec![0; hand];
            mode(1);
            cast(&mut g, n("Test of Id"), plain());
            assert_eq!(drawn(&g, 0), 2 * hand, "if you do");
            assert_eq!(g.players[0].hand.len(), 2 * hand);
        }
    });
    cards.check("Kobayashi Maru Scenario", || {
        let mut g = table(&d, 0);
        let (small, big) = (put(&mut g, 1, CUB), put(&mut g, 1, n("Free")));
        let k = put(&mut g, 0, n("Koba"));
        // Each mode once: the last one left loses the game.
        for turn in 0..4 {
            assert!(g.players[0].alive, "{turn}");
            phase(&mut g, 0, Phase::Upkeep);
        }
        assert!(!g.players[0].alive, "{:?}", g.log);
        assert!(g.idx(big).is_some());
        let _ = (small, k);
        let mut g = table(&d, 0);
        let (small, big) = (put(&mut g, 1, CUB), put(&mut g, 1, n("Free")));
        put(&mut g, 0, n("Koba"));
        mode(0);
        phase(&mut g, 0, Phase::Upkeep);
        assert_eq!((g.idx(small), g.idx(big).is_some()), (None, true));
        mode(1);
        phase(&mut g, 0, Phase::Upkeep);
        assert_eq!(drawn(&g, 0), 2);
        mode(2);
        phase(&mut g, 0, Phase::Upkeep);
        assert_eq!(tokens(&g, 0), [(1, 1); 2]);
        assert!(g.players[0].alive);
    });
    cards.done();
}

#[test]
fn creatures_that_watch() {
    let names = [
        "Academy Instructor",
        "Armus, Skin of Evil",
        "Automated Warfare System",
        "Battle-Scarred Survivalist",
        "Captain Jean-Luc Picard",
        "Captain Michael Burnham",
        "Cetacean Ops",
        "Cleveland Booker, Empath",
        "D'Vana Tendi, Optimistic Ensign",
        "DOT-7 Repair Squad",
        "Dahar Master",
        "Dal R'El, Augment Orphan",
        "Data, New Life",
        "General Chang, Cold Warrior",
        "Gowron, Eager for Battle",
        "Grand Nagus Zek",
        "Hemmer, Fixing What Is Broken",
        "L'Rell, Fierce Visionary",
        "Lieutenant Commander Data",
        "Enterprise NX-01",
        "Munitions Enthusiast",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let ship = n("Enterprise");
    let mut cards = Cards::default();
    let officers = |g: &Game| {
        g.perms.iter().filter(|x| x.is_token() && x.subtypes == ["officer"] && x.colors == 8 && (x.base_p, x.base_t) == (1, 1)).count()
    };
    cards.check("Academy Instructor", || {
        let mut g = table(&d, 4);
        let a = put(&mut g, 0, n("Academy"));
        assert_eq!(pt(&g, a), (0, 3));
        cast(&mut g, RITE, plain());
        g.recalc();
        assert_eq!((officers(&g), pt(&g, a)), (1, (1, 3)));
        cast(&mut g, CUB, plain());
        g.recalc();
        assert_eq!((officers(&g), pt(&g, a)), (1, (1, 3)), "a creature spell; a Cub is no Officer token");
    });
    cards.check("Armus", || {
        let mut g = table(&d, 1);
        g.players[1].hand = vec![0, 1, 2];
        let a = put(&mut g, 0, n("Armus"));
        phase(&mut g, 1, Phase::End);
        assert_eq!(g.players[1].hand.len(), 3, "your end step");
        phase(&mut g, 0, Phase::End);
        assert_eq!(g.players[1].hand.len(), 1);
        assert!(has(&g, a, MENACE));
        let theirs = put(&mut g, 1, n("Dahar"));
        g.players[0].hand = vec![n("Armus")];
        let k = ability(&d, n("Armus"), "discard ~");
        assert!(g.activate_from_hand(0, 0, k));
        g.run_pending();
        g.sba();
        assert!(g.idx(theirs).is_none(), "4/3, -4/-4");
    });
    cards.check("Automated Warfare System", || {
        let mut g = table(&d, 0);
        let s = put(&mut g, 0, n("Automated"));
        trigger(&mut g, s, "attacks");
        assert_eq!((drawn(&g, 0), g.idx(s).is_some()), (0, true), "another");
        let t = token(&mut g, 0, 0);
        set(&mut g, t, |x| {
            x.base_t = 1;
            x.t = 1;
        });
        trigger(&mut g, s, "attacks");
        assert_eq!((drawn(&g, 0), g.idx(t)), (1, None), "{:?}", g.log);
        assert!(has(&g, s, FLYING));
    });
    cards.check("Battle-Scarred Survivalist", || {
        let mut g = table(&d, 0);
        let s = put(&mut g, 0, n("Battle"));
        for p in [1, 0] {
            let c = put(&mut g, p, CUB);
            kill(&mut g, c);
            assert_eq!(pt(&g, s), (2, 2), "once each turn");
        }
        assert!(has(&g, s, MENACE));
    });
    cards.check("Captain Jean-Luc Picard", || {
        let mut g = table(&d, 4);
        let cub = put(&mut g, 0, CUB);
        let pic = put(&mut g, 0, n("Captain Jean"));
        assert_eq!((pt(&g, cub), pt(&g, pic)), ((3, 3), (2, 3)));
        cast(&mut g, RITE, plain());
        assert_eq!(officers(&g), 0);
        cast(&mut g, CUB, plain());
        assert_eq!(officers(&g), 1);
        let mut g = table(&d, 2);
        put(&mut g, 0, n("Captain Jean"));
        cast(&mut g, ship, plain());
        assert_eq!(officers(&g), 1, "a Spacecraft spell");
        // Seven Officers (he is one).
        let mut g = table(&d, 0);
        let pic = put(&mut g, 0, n("Captain Jean"));
        library(&mut g, 0, &[CUB, ship, RITE]);
        let k = ability(&d, n("Captain Jean"), "tap seven");
        for i in 0..6 {
            assert!(!g.activate(0, pic, k), "{i} others");
            let t = g.make_token(0, 1, 1, 0, vec!["officer".into()]).unwrap();
            g.perms[t].sick = i % 2 == 0;
        }
        act(&mut g, pic, "tap seven");
        let s = g.perms.iter().find(|x| x.card.is_some_and(|c| c.1 == ship)).expect("the ship");
        assert_eq!((s.other_counters, s.is_creature()), (7, true));
        assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), 7);
        assert_eq!(g.players[0].library.len(), 2);
    });
    cards.check("Captain Michael Burnham", || {
        let mut g = table(&d, 0);
        let b = put(&mut g, 0, n("Captain Mich"));
        let mut seen = Vec::new();
        for _ in 0..3 {
            put(&mut g, 0, 0);
            seen.push((life(&g, 1), pt(&g, b)));
        }
        assert_eq!(seen, [(-1, (3, 3)), (-2, (4, 4)), (-3, (4, 4))], "the second time only");
        assert!(has(&g, b, TRAMPLE));
    });
    cards.check("Cetacean Ops", || {
        let mut g = table(&d, 4);
        let c = put(&mut g, 0, n("Cetacean"));
        cast(&mut g, RITE, plain());
        cast(&mut g, CUB, plain());
        assert_eq!((pt(&g, c), perm(&g, c).ward), ((4, 4), 1));
    });
    cards.check("Cleveland Booker", || {
        let mut g = table(&d, 2);
        let b = put(&mut g, 0, n("Cleveland"));
        put(&mut g, 0, 0);
        put(&mut g, 1, 0);
        assert_eq!(tokens(&g, 0), [(2, 2)]);
        let w = g.perms.iter().find(|x| x.is_token()).unwrap().clone();
        assert_eq!((w.colors, w.subtypes.clone()), (0b11000, vec!["worm".to_string()]));
        let theirs = put(&mut g, 1, CUB);
        assert!(!g.can_block(g.idx(w.id).unwrap(), g.idx(theirs).unwrap()), "this token can't block");
        act(&mut g, b, "{8}");
        assert_eq!((pt(&g, b), pt(&g, w.id), pt(&g, theirs)), ((4, 2), (4, 2), (2, 2)));
        g.cleanup(0);
        g.recalc();
        assert_eq!(pt(&g, b), (2, 2));
    });
    cards.check("D'Vana Tendi", || {
        let mut g = table(&d, 1);
        let t = put(&mut g, 0, n("D'Vana"));
        let cub = put(&mut g, 0, CUB);
        set(&mut g, cub, |x| x.tapped = true);
        act(&mut g, t, "untap another");
        assert_eq!((perm(&g, cub).tapped, perm(&g, t).tapped), (false, true));
        surveils(&mut g, 1, |g| act(g, t, "{3}"));
    });
    cards.check("DOT-7 Repair Squad", || {
        let mut g = table(&d, 2);
        let s = put(&mut g, 0, n("DOT"));
        let cub = put(&mut g, 0, CUB);
        set(&mut g, cub, |x| x.tapped = true);
        act(&mut g, s, "untap target creature");
        assert!(!perm(&g, cub).tapped && has(&g, s, FLYING));
        let k = ability(&d, n("DOT"), "untap target creature");
        assert!(!g.activate(0, s, k), "once each turn");
        let mut g = table(&d, 2);
        let s = put(&mut g, 0, n("DOT"));
        put(&mut g, 0, CUB);
        g.active = 1;
        assert!(!g.activate(0, s, k), "a sorcery");
    });
    cards.check("Dahar Master", || {
        let mut g = table(&d, 1);
        let theirs = put(&mut g, 1, CUB);
        put(&mut g, 0, n("Dahar"));
        assert!(g.idx(theirs).is_some(), "no land to sacrifice");
        let t = token(&mut g, 0, 0);
        set(&mut g, t, |x| {
            x.base_t = 1;
            x.t = 1;
        });
        put(&mut g, 0, n("Dahar"));
        assert_eq!((g.idx(t), g.idx(theirs)), (None, None), "{:?}", g.log);
    });
    cards.check("Dal R'El", || {
        let mut g = table(&d, 1);
        let r = put(&mut g, 0, n("Dal"));
        let pool = g.players[0].pool;
        put(&mut g, 0, 0);
        assert_eq!(g.players[0].pool, pool + 1);
        g.players[0].pool = 0;
        let lands = |g: &Game| g.perms.iter().filter(|x| x.is(T_LAND)).count();
        let had = lands(&g);
        act(&mut g, r, "sacrifice a land");
        assert_eq!((drawn(&g, 0), had - lands(&g)), (1, 1));
    });
    cards.check("Data, New Life", || {
        let mut g = table(&d, 0);
        let x = put(&mut g, 0, n("Data"));
        g.draw(0, 2);
        g.draw(1, 1);
        g.run_pending();
        g.recalc();
        assert_eq!(pt(&g, x), (2, 3));
    });
    cards.check("General Chang", || {
        let mut g = table(&d, 1);
        let c = put(&mut g, 0, n("General"));
        let k2 = put(&mut g, 0, n("Munitions"));
        let theirs = put(&mut g, 1, n("Munitions"));
        let t = token(&mut g, 0, 0);
        set(&mut g, t, |x| {
            x.base_t = 1;
            x.t = 1;
        });
        act(&mut g, c, "sacrifice a creature");
        assert_eq!([c, k2, theirs].map(|x| pt(&g, x)), [(2, 3), (4, 3), (3, 2)]);
        assert!(g.idx(t).is_none());
    });
    cards.check("Gowron", || {
        // A Klingon sacrificed: a card for 1 life; another creature: neither.
        for (kind, cards) in [("bear", 0), ("klingon", 1)] {
            let mut g = table(&d, 0);
            let gow = put(&mut g, 0, n("Gowron"));
            let t = g.make_token(0, 0, 1, 0, vec![kind.into()]).unwrap();
            g.perms[t].sick = false;
            act(&mut g, gow, "sacrifice another");
            assert_eq!((drawn(&g, 0), life(&g, 0)), (cards, -(cards as i32)), "{:?}", g.log);
            assert_eq!((pt(&g, gow), has(&g, gow, TRAMPLE)), ((4, 4), true));
        }
    });
    cards.check("Grand Nagus Zek", || {
        let mut g = table(&d, 0);
        let z = put(&mut g, 0, n("Grand"));
        for p in [1, 0] {
            let c = put(&mut g, p, CUB);
            kill(&mut g, c);
            g.recalc();
            assert_eq!((toks(&g, 0, Tok::Treasure), pt(&g, z)), (1, (2, 2)), "once each turn");
        }
    });
    cards.check("Hemmer", || {
        let mut g = table(&d, 0);
        let h = put(&mut g, 0, n("Hemmer"));
        let s = put(&mut g, 0, ship);
        g.recalc();
        assert!(has(&g, s, HEXPROOF), "not only as a creature");
        g.active = 1;
        g.recalc();
        assert!(!has(&g, s, HEXPROOF));
        g.players[0].hand = vec![0];
        let i = g.idx(h).unwrap();
        g.perms[i].tapped = true;
        g.became_tapped(h);
        g.run_pending();
        assert_eq!((drawn(&g, 0), g.players[0].hand.len(), g.players[0].graveyard.len()), (1, 1, 1));
    });
    cards.check("L'Rell", || {
        let mut g = table(&d, 1);
        let l = put(&mut g, 0, n("L'Rell"));
        phase(&mut g, 1, Phase::Combat);
        assert!(tokens(&g, 0).is_empty(), "your turn");
        phase(&mut g, 0, Phase::Combat);
        let t = g.perms.iter().find(|x| x.is_token()).unwrap().clone();
        assert!(t.has(HASTE) && (t.p, t.t, t.colors) == (2, 1, 8) && t.subtypes == ["warrior", "klingon"], "{t:?}");
        surveils(&mut g, 1, |g| act(g, l, "surveil 1"));
        assert!(g.idx(t.id).is_none());
        let mut g = table(&d, 1);
        put(&mut g, 0, n("L'Rell"));
        phase(&mut g, 0, Phase::Combat);
        g.sacrifice_end_step_tokens();
        assert!(tokens(&g, 0).is_empty(), "{:?}", g.log);
    });
    cards.check("Lieutenant Commander Data", || {
        let mut g = table(&d, 1);
        let x = put(&mut g, 0, n("Lieutenant"));
        cast(&mut g, RITE, plain());
        assert_eq!(pt(&g, x), (3, 3));
        let k = ability(&d, n("Lieutenant"), "remove three");
        assert!(!g.activate(0, x, k), "one counter");
        let cub = put(&mut g, 0, CUB);
        set(&mut g, cub, |x| x.counters = 1);
        set(&mut g, x, |x| x.counters = 1);
        let s = put(&mut g, 1, CUB);
        set(&mut g, s, |x| x.counters = 5);
        assert!(!g.activate(0, x, k), "two, and an opponent's");
        set(&mut g, x, |x| x.counters = 2);
        act(&mut g, x, "remove three");
        assert_eq!((perm(&g, x).counters + perm(&g, cub).counters, drawn(&g, 0)), (0, 1));
    });
    cards.done();
}

#[test]
fn lands_mana_and_treasures() {
    let shocks = [
        ("Watery Grave", 6),
        ("Hallowed Fountain", 3),
        ("Godless Shrine", 5),
        ("Breeding Pool", 18),
        ("Steam Vents", 10),
        ("Blood Crypt", 12),
        ("Stomping Ground", 24),
        ("Overgrown Tomb", 20),
        ("Sacred Foundry", 9),
        ("Temple Garden", 17),
    ];
    let mut names: Vec<&str> = shocks.iter().map(|s| s.0).collect();
    names.extend([
        "Xenobotanist",
        "Savvy Profiteer",
        "Quark, Humble Proprietor",
        "Rok-Tahk, Budding Scientist",
        "Hit It!",
        "Isolinear Processor",
        "Unexplored Territory",
        "Replicator",
    ]);
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let mut cards = Cards::default();
    for (who, colors) in shocks {
        cards.check(who, || {
            // 2 life when the mana casts something now; tapped for free otherwise, and at 1 life.
            for (hand, at_life, pays) in [(vec![RITE], 30, true), (vec![], 30, false), (vec![RITE], 1, false)] {
                let mut g = table(&d, 0);
                put(&mut g, 0, 0);
                (g.players[0].hand, g.players[0].life) = (hand, at_life);
                let l = put(&mut g, 0, n(who));
                assert_eq!((perm(&g, l).tapped, g.players[0].life as i32 - at_life as i32), (!pays, if pays { -2 } else { 0 }));
                set(&mut g, l, |x| x.tapped = false);
                assert_eq!(mana(&g).last(), Some(&(colors, 1)));
            }
        });
    }
    cards.check("Xenobotanist", || {
        let mut g = table(&d, 0);
        put(&mut g, 0, n("Xeno"));
        assert_eq!(mana(&g), [(31, 1)]);
    });
    cards.check("Savvy Profiteer", || {
        let mut g = table(&d, 1);
        let s = put(&mut g, 0, n("Savvy"));
        assert_eq!(mana(&g).last(), Some(&(8, 1)));
        act(&mut g, s, "create a treasure");
        assert_eq!((toks(&g, 0, Tok::Treasure), perm(&g, s).tapped), (1, true));
    });
    cards.check("Quark", || {
        let mut g = table(&d, 0);
        let q = put(&mut g, 0, n("Quark"));
        for p in [0, 1] {
            g.active = p;
            phase(&mut g, p, Phase::Upkeep);
        }
        assert_eq!(toks(&g, 0, Tok::Treasure), 2, "each upkeep");
        g.active = 0;
        assert_eq!(mana(&g), [], "they can't be sacrificed");
        kill(&mut g, q);
        assert_eq!(mana(&g).len(), 2);
    });
    cards.check("Rok-Tahk", || {
        let mut g = table(&d, 0);
        let cub = put(&mut g, 0, CUB);
        let theirs = put(&mut g, 1, CUB);
        let r = put(&mut g, 0, n("Rok"));
        let murf = g.perms.iter().find(|x| x.is_token()).unwrap();
        assert_eq!(((murf.p, murf.t), murf.colors, murf.has(INDESTRUCTIBLE), murf.is(T_LEGENDARY)), ((0, 1), 16, true, true));
        assert_eq!(murf.subtypes, ["slug", "ooze"]);
        assert_eq!(mana(&g), [(16, 2); 2], "each creature but Murf, just made: two green");
        set(&mut g, cub, |x| x.sick = true);
        assert_eq!(mana(&g).len(), 1, "not one that just came");
        g.active = 1;
        assert!(theirs > 0 && g.sources(1).is_empty(), "only its controller's");
        kill(&mut g, r);
        assert_eq!(mana(&g), []);
    });
    cards.check("Hit It!", || {
        let mut g = table(&d, 0);
        let (cub, theirs) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
        library(&mut g, 0, &[RITE, RITE, CUB, 0, CUB, RITE]);
        put(&mut g, 0, n("Hit It"));
        assert_eq!((has(&g, cub, HASTE), has(&g, theirs, HASTE)), (true, false));
        assert_eq!((count(&g, 0, 0), g.players[0].graveyard.len(), g.players[0].library.len()), (1, 4, 1));
        assert!(g.perms.iter().all(|x| x.card != Some((0, 0)) || x.tapped));
    });
    cards.check("Isolinear Processor", || {
        // Its mana is for artifacts only.
        for (idx, castable) in [(RITE, false), (n("Replicator"), true)] {
            let mut g = table(&d, 0);
            put(&mut g, 0, 0);
            put(&mut g, 0, n("Isolinear"));
            g.players[0].hand = vec![idx];
            assert_eq!(g.cast(0, Src::Hand(0), plain()), castable);
        }
        let mut g = table(&d, 1);
        let p = put(&mut g, 0, n("Isolinear"));
        g.players[0].hand = vec![0];
        act(&mut g, p, "then discard");
        assert_eq!((drawn(&g, 0), g.players[0].graveyard.len(), perm(&g, p).tapped), (1, 1, true));
    });
    cards.check("Unexplored Territory", || {
        let mut g = table(&d, 0);
        put(&mut g, 0, 0);
        let t = put(&mut g, 0, n("Unexplored"));
        assert_eq!(mana(&g).last(), Some(&(COLORLESS, 1)));
        library(&mut g, 0, &[CUB, 1, CUB]);
        act(&mut g, t, "search your library");
        assert_eq!((g.idx(t), count(&g, 0, 1), g.players[0].library.len()), (None, 1, 2));
        assert!(g.perms.iter().all(|x| x.tapped));
    });
    cards.check("Replicator", || {
        let mut g = table(&d, 1);
        let r = put(&mut g, 0, n("Replicator"));
        assert_eq!(toks(&g, 0, Tok::Food), 1);
        act(&mut g, r, "copy of target token");
        assert_eq!(toks(&g, 0, Tok::Food), 2);
        assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Food && x.tapped).count(), 1);
    });
    cards.done();
}

#[test]
fn creatures_that_grow_and_fight() {
    let names = [
        "Mugato",
        "Syndicate Liquidators",
        "Xindi Surveyors",
        "Planetary Patrol",
        "Phlox, Unorthodox Doctor",
        "Sulu, Space Swashbuckler",
        "U.S.S. Reliant, From Hell's Heart",
        "Troubling Tribbles",
        "Hive Mind Coprocessor",
        "Antagonist Incorporator",
        "Holo-Engineer",
        "Neelix, Moral Support",
        "MACO Strike Team",
        "Moopsy",
        "Pet Sehlat",
        "Shuttle Ace",
        "Starfleet Security",
        "Starfleet Spanner Jockey",
        "Tal Shiar Analyst",
        "The Doctor, EMH",
        "The Duras Sisters",
        "Sickbay",
        "Replicator",
        "He's Dead, Jim",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let mut cards = Cards::default();
    cards.check("Mugato", || {
        let mut g = table(&d, 0);
        let m = put(&mut g, 0, n("Mugato"));
        assert_eq!(pt(&g, m), (6, 6));
        assert!([REACH, VIGILANCE, DEATHTOUCH].iter().all(|&k| has(&g, m, k)));
    });
    cards.check("Landfall", || {
        for (who, base, grows, for_good) in [("Syndicate", 4, 2, true), ("Xindi", 3, 1, true), ("Planetary", 2, 1, false)] {
            let mut g = table(&d, 0);
            let c = put(&mut g, 0, n(who));
            put(&mut g, 1, 0);
            assert_eq!(pt(&g, c).0, base, "{who}: a land of theirs");
            put(&mut g, 0, 0);
            assert_eq!(pt(&g, c).0, base + grows, "{who}");
            g.cleanup(0);
            g.recalc();
            assert_eq!(pt(&g, c).0, base + if for_good { grows } else { 0 }, "{who}");
        }
        let mut g = table(&d, 0);
        let s = put(&mut g, 0, n("Syndicate"));
        assert!(has(&g, s, TRAMPLE));
    });
    cards.check("Phlox", || {
        for counter in [0, 1] {
            let mut g = table(&d, 0);
            let cub = put(&mut g, 0, CUB);
            set(&mut g, cub, |x| x.stun = 0);
            set(&mut g, cub, |x| x.other_counters = counter);
            let p = put(&mut g, 0, n("Phlox"));
            assert!(has(&g, p, TRAMPLE));
            attack(&mut g);
            assert_eq!(drawn(&g, 0), counter as usize, "{:?}", g.log);
        }
    });
    cards.check("Sulu", || {
        for (what, cards) in [(CUB, 0), (n("U.S.S."), 1)] {
            let mut g = table(&d, 0);
            put(&mut g, 0, what);
            let s = put(&mut g, 0, n("Sulu"));
            assert!(has(&g, s, FIRST_STRIKE));
            let i = g.idx(s).unwrap();
            g.perms[i].tapped = true;
            g.emit(Ev::Tapped, 0, Some(s));
            g.run_pending();
            assert_eq!(drawn(&g, 0), cards);
        }
    });
    cards.check("U.S.S. Reliant", || {
        let mut g = table(&d, 0);
        g.players[0].graveyard = vec![n("Mugato"), CUB, RITE];
        let ship = put(&mut g, 0, n("U.S.S."));
        assert_eq!(count(&g, 0, CUB), 1, "mana value 4 or less");
        assert!(!perm(&g, ship).is_creature());
        let cub = g.perms.iter().find(|x| x.card == Some((0, CUB))).unwrap().id;
        kill(&mut g, cub);
        assert_eq!((g.players[0].graveyard.clone(), g.players[0].exile.clone()), (vec![n("Mugato"), RITE], vec![CUB]), "finality");
        super::trk_tests::charge(&mut g, ship, 10);
        assert_eq!((perm(&g, ship).is_creature(), pt(&g, ship), has(&g, ship, FLYING)), (true, (4, 3), true));
        g.players[0].graveyard.push(CUB);
        attack(&mut g);
        assert_eq!((life(&g, 1), count(&g, 0, CUB)), (40 - 30 - 4, 1), "{:?}", g.log);
    });
    cards.check("Troubling Tribbles", || {
        let mut g = table(&d, 0);
        let t = put(&mut g, 0, n("Troubling"));
        let foe = put(&mut g, 1, CUB);
        assert!(!g.can_block(g.idx(t).unwrap(), g.idx(foe).unwrap()));
        for k in [2, 4] {
            phase(&mut g, 0, Phase::Upkeep);
            assert_eq!(count(&g, 0, n("Troubling")), k, "each of them");
        }
        assert_eq!(g.perms.iter().filter(|x| x.is_token()).count(), 3);
    });
    cards.check("Hive Mind and Antagonist", || {
        for (who, lands) in [("Hive", 0), ("Antagonist", 1)] {
            let mut g = table(&d, lands);
            put(&mut g, 0, n(who));
            put(&mut g, 0, CUB);
            attack(&mut g);
            let borg = (n(who) == n("Hive")) as usize;
            if borg == 1 {
                assert_eq!((drawn(&g, 0), life(&g, 0)), (1, -1), "{who}: only the artifact creature: {:?}", g.log);
            } else {
                let t: Vec<_> = g.perms.iter().filter(|x| x.is_token()).collect();
                assert_eq!(t.len(), 1, "{who}: {:?}", g.log);
                assert_eq!((t[0].p, t[0].t, t[0].colors, t[0].is(T_ARTIFACT)), (1, 1, 0, true));
                assert_eq!(t[0].subtypes, ["borg"]);
            }
        }
    });
    cards.check("Holo-Engineer", || {
        let mut g = table(&d, 0);
        put(&mut g, 0, n("Holo"));
        assert_eq!(tokens(&g, 0), [(3, 3)]);
        put(&mut g, 0, n("Replicator"));
        put(&mut g, 1, n("Replicator"));
        assert_eq!((tokens(&g, 0), toks(&g, 0, Tok::Food), toks(&g, 1, Tok::Food)), (vec![(3, 3); 2], 0, 1));
        assert!(g.perms.iter().filter(|x| x.is_token() && x.ctrl == 0).all(|x| {
            x.is(T_ARTIFACT) && x.is_creature() && x.colors == 0 && x.subtypes == ["illusion"]
        }));
    });
    cards.check("Neelix", || {
        let mut g = table(&d, 1);
        let x = put(&mut g, 0, n("Neelix"));
        assert_eq!(toks(&g, 0, Tok::Food), 1);
        g.gain_life(1, 3);
        g.run_pending();
        assert_eq!(pt(&g, x), (1, 1), "you, not they");
        g.gain_life(0, 3);
        g.run_pending();
        assert_eq!(pt(&g, x), (2, 2));
    });
    cards.check("MACO Strike Team", || {
        let mut g = table(&d, 2);
        put(&mut g, 1, n("MACO"));
        put(&mut g, 1, CUB);
        cast(&mut g, n("The Doctor"), plain());
        assert_eq!(tokens(&g, 1), [], "its own creature targeted by its own controller");
        let mut g = table(&d, 1);
        put(&mut g, 1, n("MACO"));
        put(&mut g, 1, CUB);
        cast(&mut g, n("He's Dead"), plain());
        assert_eq!(tokens(&g, 1), [(1, 1)], "{:?}", g.log);
        assert!(g.perms.iter().any(|x| x.is_token() && x.tapped));
    });
    cards.check("Moopsy", || {
        let mut g = table(&d, 1);
        let m = put(&mut g, 0, n("Moopsy"));
        assert_eq!((has(&g, m, DEATHTOUCH), has(&g, m, REACH)), (true, false));
        act(&mut g, m, "gains reach");
        assert!(has(&g, m, REACH));
        g.cleanup(0);
        g.recalc();
        assert!(!has(&g, m, REACH));
    });
    cards.check("Pet Sehlat", || {
        for others in [0, 1] {
            let mut g = table(&d, 0);
            put(&mut g, 0, n("Pet"));
            for _ in 0..others {
                put(&mut g, 0, CUB);
            }
            attack(&mut g);
            assert_eq!(life(&g, 1) - 10, if others == 1 { -6 } else { 0 }, "{:?}", g.log);
        }
    });
    cards.check("Shuttle Ace", || {
        let mut g = table(&d, 0);
        let a = put(&mut g, 0, n("Shuttle"));
        g.recalc();
        assert!(has(&g, a, FLYING));
        attack(&mut g);
        assert_eq!((life(&g, 1), life(&g, 0)), (6, 2));
        g.active = 1;
        g.recalc();
        assert!(!has(&g, a, FLYING));
    });
    cards.check("Starfleet Security", || {
        for p in [0, 1] {
            let mut g = table(&d, 0);
            let s = put(&mut g, 0, n("Starfleet Sec"));
            assert!(has(&g, s, HASTE));
            g.active = p;
            kill(&mut g, s);
            assert_eq!(toks(&g, 0, Tok::Clue), 1 - p, "during your turn");
        }
    });
    cards.check("Starfleet Spanner Jockey", || {
        let mut g = table(&d, 1);
        let s = put(&mut g, 0, n("Starfleet Spa"));
        set(&mut g, s, |x| x.sick = false);
        assert!(!g.can_attack(g.idx(s).unwrap()));
        cast(&mut g, CUB, plain());
        assert!(!g.can_attack(g.idx(s).unwrap()));
        cast(&mut g, RITE, plain());
        g.recalc();
        assert!(g.can_attack(g.idx(s).unwrap()));
    });
    cards.check("Tal Shiar Analyst", || {
        let mut g = table(&d, 1);
        let t = put(&mut g, 0, n("Tal"));
        act(&mut g, t, "1 damage to each opponent");
        assert_eq!((life(&g, 1), perm(&g, t).tapped), (-1, true));
        cast(&mut g, CUB, plain());
        assert!(perm(&g, t).tapped);
        cast(&mut g, RITE, plain());
        assert!(!perm(&g, t).tapped);
    });
    cards.check("The Doctor", || {
        let mut g = table(&d, 0);
        let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, CUB));
        set(&mut g, b, |x| x.counters = 1);
        let doc = put(&mut g, 0, n("The Doctor"));
        let total: i32 = [a, b, doc].iter().map(|&x| perm(&g, x).counters as i32).sum();
        // One counter on some creature, then one on each creature with a counter.
        let some = [a, b, doc].iter().filter(|&&x| perm(&g, x).counters > 0).count() as i32;
        assert_eq!(total, 2 + some, "{:?}", g.log);
        assert!(some <= 2 && perm(&g, b).counters >= 2);
    });
    cards.check("The Duras Sisters", || {
        let mut g = table(&d, 0);
        let s = put(&mut g, 0, n("The Duras"));
        kill(&mut g, s);
        let t = g.perms.iter().find(|x| x.is_token()).unwrap();
        assert_eq!(((t.p, t.t), t.colors, t.has(HASTE)), ((2, 1), 8, true));
        assert_eq!(t.subtypes, ["warrior", "klingon"]);
    });
    cards.check("Sickbay", || {
        let mut g = table(&d, 0);
        put(&mut g, 0, n("Sickbay"));
        put(&mut g, 1, CUB);
        assert_eq!(life(&g, 0), 0);
        let cub = put(&mut g, 0, CUB);
        assert_eq!(life(&g, 0), 1);
        g.gain_life(0, 2);
        phase(&mut g, 0, Phase::Combat);
        assert_eq!(pt(&g, cub), (6, 6), "one plus the 3 life gained this turn");
    });
    cards.done();
}

/// The ability in player 0's graveyard of card `idx` that says `what`, used.
fn from_grave(g: &mut Game, d: &Prepared, idx: u16, what: &str) -> bool {
    let slot = g.players[0].graveyard.iter().position(|&c| c == idx).unwrap();
    let done = g.activate_from_graveyard(0, slot, ability(d, idx, what));
    g.run_pending();
    g.sba();
    done
}

#[test]
fn equipment_and_the_graveyard() {
    let names = [
        "Bat'leth",
        "Type-2 Phaser",
        "Combadge",
        "Captain's Tutelage",
        "Photosynthetic Physician",
        "Relentless Drednok",
        "Tasha Yar, Out of Time",
        "Horta",
        "Humpback Whales",
        "Ravenous Cosmozoan",
        "Picard, Leading by Example",
        "Rutherford, Upgraded Ensign",
        "Spock, Always Your Friend",
        "Hoshi Sato, Exolinguist",
        "Worf, Intelligence Contractor",
        "Enterprise NX-01",
        "Mugato",
        "Tenacious Drone",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let mut cards = Cards::default();
    cards.check("Bat'leth", || {
        let mut g = table(&d, 1);
        let cub = put(&mut g, 0, CUB);
        let (small, big) = (put(&mut g, 1, CUB), put(&mut g, 1, n("Mugato")));
        set(&mut g, small, |x| x.counters = 1);
        let e = put(&mut g, 0, n("Bat'leth"));
        assert!(pt(&g, small) == (1, 1) || pt(&g, big) == (4, 4), "{:?}", g.log);
        assert_eq!(pt(&g, cub), (2, 2));
        assert!(g.equip(0, e, cub));
        g.run_pending();
        assert_eq!(pt(&g, cub), (4, 2));
        assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), 2, "equip {{2}}");
    });
    cards.check("Type-2 Phaser", || {
        let mut g = table(&d, 1);
        let (cub, foe) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
        let e = put(&mut g, 0, n("Type-2"));
        assert_eq!((perm(&g, foe).tapped, perm(&g, foe).stun, perm(&g, cub).tapped), (true, 1, false));
        assert!(g.equip(0, e, cub));
        g.run_pending();
        assert_eq!(pt(&g, cub), (5, 2));
        assert_eq!(g.perms.iter().filter(|x| x.tapped && x.ctrl == 0).count(), 3, "equip {{3}}");
    });
    cards.check("Combadge", || {
        // One creature with a badge: it can be blocked; two of them: neither can.
        for both in [false, true] {
            let mut g = table(&d, 2);
            cast(&mut g, n("Combadge"), plain());
            let badges: Vec<u32> = g.perms.iter().filter(|x| x.is(T_EQUIPMENT)).map(|x| x.id).collect();
            assert_eq!(badges.len(), 2, "{:?}", g.log);
            assert_eq!(badges.iter().filter(|&&b| perm(&g, b).is_token()).count(), 1);
            let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, CUB));
            assert!(g.equip(0, badges[0], a), "{:?}", g.log);
            assert!(!both || g.equip(0, badges[1], b), "{:?}", g.log);
            g.run_pending();
            for _ in 0..4 {
                put(&mut g, 1, n("Mugato"));
            }
            untap(&mut g);
            for c in [a, b] {
                set(&mut g, c, |x| x.goad = 0b10); // (made to attack)
            }
            g.players[1].life = 3;
            g.combat(0);
            assert_eq!(g.players[1].life < 3, both, "{:?}", g.log);
        }
    });
    cards.check("Captain's Tutelage", || {
        let mut g = table(&d, 1);
        let cub = put(&mut g, 0, CUB);
        assert!(d.cards[n("Captain's") as usize].kw & FLASH != 0);
        cast(&mut g, n("Captain's"), plain());
        assert_eq!((pt(&g, cub), has(&g, cub, FIRST_STRIKE)), ((4, 2), true));
        g.cleanup(0);
        g.recalc();
        assert_eq!((pt(&g, cub), has(&g, cub, FIRST_STRIKE)), ((4, 2), false));
    });
    cards.check("Photosynthetic Physician", || {
        let mut g = table(&d, 1);
        let p = put(&mut g, 0, n("Photo"));
        assert_eq!((pt(&g, p), has(&g, p, REACH)), ((5, 5), true));
        kill(&mut g, p);
        g.active = 1;
        assert!(!from_grave(&mut g, &d, n("Photo"), "exile ~ from your graveyard"), "only as a sorcery");
        g.active = 0;
        assert!(from_grave(&mut g, &d, n("Photo"), "exile ~ from your graveyard"));
        assert_eq!((tokens(&g, 0), g.players[0].exile.clone()), (vec![(1, 1)], vec![n("Photo")]));
    });
    cards.check("Relentless Drednok", || {
        let mut g = table(&d, 1);
        let p = put(&mut g, 0, n("Relent"));
        assert!(has(&g, p, LIFELINK));
        kill(&mut g, p);
        assert!(from_grave(&mut g, &d, n("Relent"), "exile ~ from your graveyard"));
        assert_eq!((drawn(&g, 0), life(&g, 0), g.players[0].exile.len()), (1, -1, 1));
    });
    cards.check("Tasha Yar", || {
        let mut g = table(&d, 1);
        let t = put(&mut g, 0, n("Tasha"));
        assert!(has(&g, t, HASTE));
        kill(&mut g, t);
        assert_eq!((g.players[0].playable.len(), g.players[0].exile.len()), (1, 1), "its top card");
        assert!(from_grave(&mut g, &d, n("Tasha"), "copy of"));
        let c: Vec<u32> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.id).collect();
        assert_eq!((c.len(), pt(&g, c[0]), has(&g, c[0], HASTE)), (1, (2, 1), true));
        assert_eq!(g.players[0].exile.len(), 2);
        g.sacrifice_end_step_tokens();
        g.run_pending();
        assert_eq!((g.idx(c[0]), g.players[0].exile.len()), (None, 3), "sacrificed, and dies");
    });
    cards.check("Horta and Humpback Whales", || {
        for (who, kws) in [("Horta", TRAMPLE), ("Humpback", VIGILANCE)] {
            let mut g = table(&d, 1);
            let c = put(&mut g, 0, n(who));
            assert!(has(&g, c, kws));
            assert_eq!(perm(&g, c).ward, if who == "Horta" { 0 } else { 2 });
            library(&mut g, 0, &[CUB, 3, CUB]);
            g.players[0].hand = vec![n(who)];
            assert!(g.cycle(0, 0));
            g.run_pending();
            assert_eq!((g.players[0].hand.clone(), g.players[0].graveyard.clone()), (vec![3], vec![n(who)]));
            assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), 2);
        }
    });
    cards.check("Ravenous Cosmozoan", || {
        let mut g = table(&d, 1);
        g.players[0].hand = vec![n("Raven")];
        g.players[0].graveyard = vec![RITE, CUB, 0, n("Bat'leth"), RITE];
        let cost = g.cast_cost(0, Src::Hand(0), plain()).unwrap();
        assert_eq!(cost.total(), 3, "{{5}}{{R}} less one for each noncreature, nonland card");
        cast(&mut g, n("Raven"), plain());
        let c = g.perms.last().unwrap();
        assert!(c.has(FLYING) && c.has(HASTE));
    });
    cards.check("Picard", || {
        let mut g = table(&d, 1);
        let (p, cub) = (put(&mut g, 0, n("Picard")), put(&mut g, 0, CUB));
        set(&mut g, p, |x| x.counters = 1);
        act(&mut g, p, "another target creature");
        assert_eq!((pt(&g, cub), pt(&g, p), perm(&g, p).tapped), ((5, 5), (3, 3), true));
        g.active = 1;
        g.recalc();
        set(&mut g, p, |x| x.tapped = false);
        assert!(!g.activate(0, p, ability(&d, n("Picard"), "another target creature")), "only as a sorcery");
    });
    cards.check("Rutherford", || {
        let mut g = table(&d, 2);
        library(&mut g, 0, &[RITE, CUB, 0, n("Combadge"), CUB, RITE, 0]);
        let r = put(&mut g, 0, n("Ruther"));
        assert_eq!((g.players[0].hand.clone(), g.players[0].library.len()), (vec![n("Combadge")], 6));
        assert_eq!(g.players[0].library[5], RITE, "the seventh card is on top now");
        cast(&mut g, RITE, plain());
        assert_eq!(pt(&g, r), (2, 2));
        cast(&mut g, n("Enterprise"), plain());
        assert_eq!(g.perms.iter().map(|x| x.counters).sum::<i16>(), 1, "{:?}", g.log);
    });
    cards.check("Spock", || {
        // A noncreature, nonland card among the top four.
        let mut g = table(&d, 0);
        library(&mut g, 0, &[RITE, CUB, 0, RITE, CUB]);
        put(&mut g, 0, n("Spock"));
        assert_eq!((g.players[0].hand.clone(), g.players[0].library.len()), (vec![RITE], 4));
        let mut g = table(&d, 0);
        library(&mut g, 0, &[RITE, CUB, 0, CUB, CUB]);
        put(&mut g, 0, n("Spock"));
        assert_eq!((g.players[0].hand.len(), g.players[0].library.len()), (0, 5), "none there");
    });
    cards.check("Hoshi Sato", || {
        // Bear, Human and Scientist: three; a Borg doesn't count.
        let mut g = table(&d, 0);
        put(&mut g, 0, CUB);
        put(&mut g, 0, n("Tenacious"));
        library(&mut g, 0, &[n("Mugato"), RITE, 0, 0, 0]);
        put(&mut g, 0, n("Hoshi"));
        assert_eq!((g.players[0].hand.len(), g.players[0].library.len()), (1, 4));
        assert_eq!(g.players[0].library[2..], [n("Mugato"), RITE], "three looked at: {:?}", g.log);
    });
    cards.check("Worf", || {
        let mut g = table(&d, 0);
        let (cub, big) = (put(&mut g, 1, CUB), put(&mut g, 1, n("Mugato")));
        set(&mut g, cub, |x| x.tapped = true);
        put(&mut g, 0, n("Worf"));
        let c = perm(&g, cub);
        assert_eq!((c.ctrl, c.tapped, c.has(HASTE), perm(&g, big).ctrl), (0, false, true, 1));
        assert!(["bear", "warrior"].iter().all(|t| c.subtypes.iter().any(|s| s == t)), "{:?}", c.subtypes);
        g.cleanup(0);
        g.recalc();
        assert_eq!(perm(&g, cub).ctrl, 1);
        assert!(!perm(&g, cub).subtypes.iter().any(|s| s == "warrior"));
    });
    cards.done();
}

#[test]
fn spells_and_sagas() {
    let names = [
        "Amok Time",
        "Common Goal",
        "Guidance Failure",
        "He's Dead, Jim",
        "I'm a Doctor, Not a . . .",
        "In the Pale Moonlight",
        "Plasma Cascade",
        "Red Alert!",
        "Reckless Impulse",
        "Shields Up!",
        "Test of Loyalty",
        "Test of Priorities",
        "The Needs of the Many",
        "Year of Hell",
        "Death Is Irrelevant",
        "Enterprise NX-01",
        "Mugato",
        "Tenacious Drone",
        "Assembly Specialist",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let (big, ship, borg) = (n("Mugato"), n("Enterprise"), n("Tenacious"));
    let mut cards = Cards::default();
    cards.check("Amok Time", || {
        let mut g = table(&d, 0);
        g.players[0].hand.clear();
        let (mine, foe) = (put(&mut g, 0, big), put(&mut g, 1, CUB));
        let s = put(&mut g, 0, n("Amok"));
        assert_eq!((g.idx(foe), perm(&g, mine).damage), (None, 2), "chapter I: {:?}", g.log);
        trigger(&mut g, s, "ii — ");
        assert_eq!(life(&g, 0), 3);
        g.players[0].graveyard = vec![RITE, CUB];
        trigger(&mut g, s, "iii — ");
        assert_eq!((g.players[0].hand.clone(), g.players[0].graveyard[0]), (vec![CUB], RITE));
    });
    cards.check("In the Pale Moonlight", || {
        let mut g = table(&d, 0);
        put(&mut g, 0, CUB);
        put(&mut g, 1, CUB);
        let t = g.make_token(1, 1, 1, 0, vec![]).unwrap();
        let t = g.perms[t].id;
        let s = put(&mut g, 0, n("In the Pale"));
        assert_eq!((count(&g, 1, CUB), g.idx(t).is_some(), count(&g, 0, CUB)), (0, true, 1), "nontoken, and only theirs");
        trigger(&mut g, s, "ii — ");
        assert_eq!(toks(&g, 0, Tok::Clue), 1);
        trigger(&mut g, s, "iii — ");
        assert_eq!(toks(&g, 0, Tok::Clue) + count(&g, 0, CUB), 1, "one of them sacrificed");
        let r: Vec<_> = g.perms.iter().filter(|x| x.is_token() && x.is_creature() && x.ctrl == 0).collect();
        assert_eq!(r.len(), 2);
        assert!(r.iter().all(|x| (x.p, x.t, x.colors) == (2, 2, 4) && x.subtypes == ["romulan"]));
        // Nothing to sacrifice: no Romulans.
        let mut g = table(&d, 0);
        let s = put(&mut g, 0, n("In the Pale"));
        trigger(&mut g, s, "iii — ");
        assert_eq!(tokens(&g, 0), []);
    });
    cards.check("Year of Hell", || {
        let mut g = table(&d, 0);
        let s = put(&mut g, 0, n("Year"));
        assert_eq!([0, 1].map(|p| (drawn(&g, p), life(&g, p))), [(1, -2); 2]);
        trigger(&mut g, s, "i, ii, iii — ");
        assert_eq!([0, 1].map(|p| (drawn(&g, p), life(&g, p))), [(2, -4); 2]);
    });
    cards.check("Common Goal", || {
        for mine in [vec![CUB], vec![CUB, borg]] {
            let mut g = table(&d, 1);
            for &c in &mine {
                put(&mut g, 0, c);
            }
            let foe = put(&mut g, 1, big);
            cast(&mut g, n("Common"), plain());
            assert_eq!(perm(&g, foe).damage as usize, 2 * mine.len(), "{:?}", g.log);
        }
    });
    cards.check("Guidance Failure", || {
        let mut g = table(&d, 1);
        put(&mut g, 0, CUB);
        let foe = put(&mut g, 1, big);
        cast(&mut g, n("Guidance"), plain());
        assert!(g.idx(foe).is_none());
        assert_eq!(g.players[1].library.len(), 31);
        assert!([0, 30].iter().any(|&k| g.players[1].library[k] == big), "top or bottom");
        // A Spacecraft that isn't a creature.
        let mut g = table(&d, 1);
        let s = put(&mut g, 1, ship);
        assert!(!perm(&g, s).is_creature());
        cast(&mut g, n("Guidance"), plain());
        assert!(g.idx(s).is_none());
        assert_eq!(g.players[1].library.len(), 31);
    });
    cards.check("He's Dead, Jim", || {
        let mut g = table(&d, 0);
        let foe = put(&mut g, 1, big);
        surveils(&mut g, 1, |g| cast(g, n("He's"), plain()));
        assert_eq!((g.idx(foe), g.players[1].graveyard.clone()), (None, vec![big]));
    });
    cards.check("I'm a Doctor", || {
        let mut g = table(&d, 1);
        let cub = put(&mut g, 0, CUB);
        set(&mut g, cub, |x| x.tapped = true);
        cast(&mut g, n("I'm"), plain());
        let c = perm(&g, cub);
        assert_eq!((pt(&g, cub), c.counters, c.tapped), ((4, 4), 1, false));
        assert_eq!(c.subtypes, ["doctor"], "becomes a Doctor (no longer a Bear)");
        g.cleanup(0);
        g.recalc();
        assert_eq!((pt(&g, cub), perm(&g, cub).subtypes.clone()), ((3, 3), vec!["bear".to_string()]));
    });
    cards.check("Plasma Cascade", || {
        let mut g = table(&d, 1);
        let foe = put(&mut g, 1, borg);
        g.players[0].hand = vec![0];
        cast(&mut g, n("Plasma"), plain());
        assert!(g.idx(foe).is_none() || life(&g, 1) == -3);
        // A card discarded: one drawn; none: none.
        assert_eq!(drawn(&g, 0), g.players[0].graveyard.iter().filter(|&&c| c == 0).count(), "{:?}", g.log);
        let mut g = table(&d, 1);
        cast(&mut g, n("Plasma"), plain());
        assert_eq!((life(&g, 1), drawn(&g, 0)), (-3, 0));
    });
    cards.check("Red Alert!", || {
        let mut g = table(&d, 1);
        let (cub, foe) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
        g.players[0].hand = vec![n("Red")];
        assert_eq!(g.cast_cost(0, Src::Hand(0), plain()).unwrap().total(), 3);
        cast(&mut g, n("Red"), plain());
        assert_eq!((pt(&g, cub), pt(&g, foe)), ((4, 2), (2, 2)));
    });
    cards.check("Reckless Impulse", || {
        let mut g = table(&d, 1);
        library(&mut g, 0, &[CUB, RITE, 0]);
        cast(&mut g, n("Reckless"), plain());
        let mut got: Vec<u16> = g.players[0].exile.clone();
        got.sort();
        assert_eq!((got, g.players[0].playable.len(), g.players[0].library.len()), (vec![0, RITE], 2, 1));
        let left = g.players[0].playable.len();
        g.cleanup(0);
        assert_eq!(g.players[0].playable.len(), left, "until the end of your next turn");
    });
    cards.check("Shields Up!", || {
        for (what, counter) in [(CUB, 1), (ship, 0)] {
            let mut g = table(&d, 1);
            let c = put(&mut g, 0, what);
            cast(&mut g, n("Shields"), plain());
            assert!(has(&g, c, HEXPROOF) && has(&g, c, INDESTRUCTIBLE), "{:?}", g.log);
            assert_eq!(perm(&g, c).counters, counter);
            g.cleanup(0);
            g.recalc();
            assert!(!has(&g, c, HEXPROOF) && !has(&g, c, INDESTRUCTIBLE));
        }
    });
    cards.check("Test of Loyalty", || {
        // (A bot exiles from an opponent's graveyard.)
        let mut g = table(&d, 1);
        g.players[1].graveyard = vec![CUB];
        mode(0);
        cast(&mut g, n("Test of Loy"), plain());
        assert_eq!((g.players[1].exile.clone(), drawn(&g, 0)), (vec![CUB], 1));
        let mut g = table(&d, 1);
        g.players[0].graveyard = vec![RITE, CUB];
        mode(1);
        cast(&mut g, n("Test of Loy"), plain());
        assert_eq!((g.players[0].hand.clone(), g.players[0].graveyard.clone()), (vec![CUB], vec![RITE, n("Test of Loy")]));
    });
    cards.check("Test of Priorities", || {
        let mut g = table(&d, 0);
        mode(0);
        g.players[0].hand.clear();
        for _ in 0..3 {
            for l in 0..5 {
                put(&mut g, 0, l);
            }
        }
        library(&mut g, 0, &[RITE, CUB, 0, 0]);
        cast(&mut g, n("Test of Pri"), plain());
        assert_eq!((g.players[0].graveyard.clone(), g.players[0].hand.clone()), (vec![0, 0, n("Test of Pri")], vec![CUB]), "surveil, then draw");
        let mut g = table(&d, 1);
        let made = n("Assembly");
        put(&mut g, 0, made);
        assert_eq!(tokens(&g, 0).len(), 1);
        mode(1);
        cast(&mut g, n("Test of Pri"), plain());
        assert_eq!((count(&g, 0, made), g.players[0].exile.clone()), (0, vec![made]), "until the next end step");
        g.run_delayed(Phase::End);
        g.run_pending();
        assert_eq!((count(&g, 0, made), tokens(&g, 0).len()), (1, 2), "{:?}", g.log);
    });
    cards.check("The Needs of the Many", || {
        let mut g = table(&d, 1);
        g.players[0].hand = vec![n("The Needs")];
        assert!(!g.cast(0, Src::Hand(0), plain()), "a creature to sacrifice");
        g.players[0].hand.clear();
        let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, big));
        cast(&mut g, n("The Needs"), plain());
        assert!(g.idx(a).is_none());
        assert!(has(&g, b, HEXPROOF) && has(&g, b, INDESTRUCTIBLE));
        assert_eq!(g.players[0].exile, [n("The Needs")]);
        assert!(g.player_hexproof(0));
        let foe = put(&mut g, 1, big);
        assert!(g.idx(foe).is_some());
        g.active = 1;
        untap(&mut g);
        set(&mut g, b, |x| x.tapped = true);
        g.combat(1);
        assert_eq!(life(&g, 0), 0, "all damage prevented: {:?}", g.log);
        g.cleanup(1);
        g.recalc();
        assert!(!g.player_hexproof(0) && !has(&g, b, HEXPROOF));
    });
    cards.check("Death Is Irrelevant", || {
        let mut g = table(&d, 0);
        put(&mut g, 0, n("Death"));
        g.players[1].graveyard = vec![RITE, big];
        phase(&mut g, 0, Phase::End);
        let x = g.perms.last().unwrap();
        assert_eq!((x.ctrl, x.counters, x.is(T_ARTIFACT), x.subtypes.clone()), (0, 1, true, vec!["borg".to_string()]), "{:?}", g.log);
        assert!(x.has(INDESTRUCTIBLE));
        assert_eq!(g.players[1].graveyard, [RITE]);
    });
    cards.done();
}

/// Casts card `idx` of player 0's graveyard, if that's allowed.
fn cast_grave(g: &mut Game, idx: u16) -> bool {
    let k = g.players[0].graveyard.iter().position(|&c| c == idx).unwrap();
    let done = g.cast(0, Src::Graveyard(k), plain());
    g.run_pending();
    g.sba();
    done
}

#[test]
fn cards_cast_from_elsewhere_and_odd_costs() {
    let names = [
        "Storied Veteran",
        "Overflow Submatrix",
        "Khan, Vengeful Heart",
        "Eject the Warp Core",
        "Highly Illogical",
        "De-evolve",
        "Gray and Adira, Forever Joined",
        "Mirror Universe Intrusion",
        "Dominion Infiltration",
        "Tenacious Drone",
        "Mugato",
        "Assembly Specialist",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let (borg, big) = (n("Tenacious"), n("Mugato"));
    let mut cards = Cards::default();
    cards.check("Storied Veteran", || {
        let mut g = table(&d, 1);
        let vet = n("Storied");
        let foe = put(&mut g, 1, CUB);
        g.players[0].graveyard = vec![CUB, vet];
        assert!(!cast_grave(&mut g, CUB));
        assert!(cast_grave(&mut g, vet), "{:?}", g.log);
        let v = g.perms.iter().find(|x| x.card == Some((0, vet))).unwrap().id;
        assert!(perm(&g, v).finality);
        set(&mut g, v, |x| x.sick = false);
        assert!(!g.can_block(g.idx(v).unwrap(), g.idx(foe).unwrap()));
        kill(&mut g, v);
        assert_eq!((g.players[0].exile.clone(), g.players[0].graveyard.clone()), (vec![vet], vec![CUB]));
        // From the hand, it has none.
        let mut g = table(&d, 1);
        cast(&mut g, vet, plain());
        assert!(!g.perms.last().unwrap().finality);
    });
    cards.check("Overflow Submatrix", || {
        let mut g = table(&d, 3);
        g.players[0].graveyard = vec![CUB, borg, n("Assembly")];
        assert!(!cast_grave(&mut g, borg));
        put(&mut g, 0, n("Overflow"));
        assert!(!cast_grave(&mut g, CUB), "an artifact creature");
        g.active = 1;
        assert!(!cast_grave(&mut g, borg), "during your turns");
        g.active = 0;
        assert!(cast_grave(&mut g, borg), "{:?}", g.log);
        assert!(g.perms.iter().any(|x| x.card == Some((0, borg)) && x.finality));
        assert!(!cast_grave(&mut g, n("Assembly")), "once a turn");
        g.cleanup(0);
        g.ext.step = Step::Main1;
        untap(&mut g);
        assert!(cast_grave(&mut g, n("Assembly")), "the next turn");
    });
    cards.check("Khan", || {
        let khan = n("Khan");
        // Another creature or artifact for two cards.
        let mut g = table(&d, 2);
        g.players[0].hand.clear();
        put(&mut g, 0, n("Assembly"));
        let k = put(&mut g, 0, khan);
        assert_eq!((drawn(&g, 0), tokens(&g, 0).len() + count(&g, 0, n("Assembly"))), (2, 1), "one of the two: {:?}", g.log);
        let i = g.idx(k).unwrap();
        g.leave(i, Zone::Exile, false);
        g.run_pending();
        g.sba();
        assert_eq!(g.players[0].exile, [khan]);
        untap(&mut g);
        for _ in 0..2 {
            g.cleanup(0);
        }
        g.ext.step = Step::Main1;
        let p = g.players[0].playable.iter().position(|x| x.card == (0, khan)).unwrap();
        assert!(g.cast(0, Src::Exile(p), plain()), "{:?}", g.log);
        g.run_pending();
        assert_eq!((count(&g, 0, khan), g.players[0].exile.len(), g.players[0].playable.len()), (1, 0, 0));
        // Exiled from the graveyard: castable too; an opponent isn't who may.
        g.players[1].exile.push(khan);
        g.sba();
        assert_eq!([0, 1].map(|p| g.players[p].playable.len()), [0, 1], "its owner");
    });
    cards.check("Eject the Warp Core", || {
        let kick = CastOpts { kicker: true, ..plain() };
        let mut g = table(&d, 1);
        let foe = put(&mut g, 1, big);
        cast(&mut g, n("Eject"), plain());
        assert_eq!(pt(&g, foe), (4, 4));
        let mut g = table(&d, 1);
        let foe = put(&mut g, 1, big);
        g.players[0].hand = vec![n("Eject")];
        assert!(!g.cast(0, Src::Hand(0), kick), "an artifact or creature to sacrifice");
        g.players[0].hand.clear();
        let cub = put(&mut g, 0, CUB);
        cast(&mut g, n("Eject"), kick);
        assert_eq!((g.idx(cub), g.idx(foe)), (None, None), "{:?}", g.log);
        assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), 2, "no more mana");
    });
    cards.check("De-evolve", || {
        let mut g = table(&d, 2);
        let foe = put(&mut g, 1, big);
        let mine = put(&mut g, 0, CUB);
        cast(&mut g, n("De-ev"), plain());
        let aura = g.perms.last().unwrap();
        assert_eq!(aura.attached, Some(foe), "{:?}", g.log);
        let aura = aura.id;
        assert_eq!((pt(&g, foe), perm(&g, foe).subtypes.clone(), perm(&g, foe).colors), ((2, 6), vec!["salamander".to_string()], 16));
        assert!(!g.can_block(g.idx(foe).unwrap(), g.idx(mine).unwrap()));
        g.players[0].graveyard = vec![RITE; 6];
        g.active = 1;
        phase(&mut g, 1, Phase::Upkeep);
        assert!(g.idx(foe).is_some());
        g.players[0].graveyard.push(RITE);
        let mut h = g;
        phase(&mut h, 1, Phase::Upkeep);
        assert_eq!((h.idx(foe), h.players[1].exile.clone(), h.idx(aura)), (None, vec![big], None), "{:?}", h.log);
        // Gone, the creature is what it was.
        let mut g = table(&d, 2);
        let foe = put(&mut g, 1, big);
        cast(&mut g, n("De-ev"), plain());
        let aura = g.perms.last().unwrap().id;
        kill(&mut g, aura);
        g.recalc();
        assert_eq!((pt(&g, foe), perm(&g, foe).subtypes.clone()), ((6, 6), vec!["ape".to_string(), "beast".to_string()]));
    });
    cards.check("Gray and Adira", || {
        let mut g = table(&d, 1);
        put(&mut g, 0, big);
        let gray = put(&mut g, 0, n("Gray"));
        phase(&mut g, 0, Phase::Combat);
        assert_eq!(tokens(&g, 0), [], "a noncreature spell first");
        cast(&mut g, RITE, plain());
        phase(&mut g, 0, Phase::Combat);
        let t = g.perms.iter().find(|x| x.is_token()).unwrap_or_else(|| panic!("{:?}", g.log));
        assert_eq!((t.has(HASTE), t.is(T_LEGENDARY)), (true, false));
        let t = t.id;
        assert!(pt(&g, t) == (6, 6) || pt(&g, t) == (2, 3));
        g.sba();
        assert!(g.idx(gray).is_some() && g.idx(t).is_some(), "no legend rule");
        g.sacrifice_end_step_tokens();
        g.run_pending();
        assert!(g.idx(t).is_none());
    });
    cards.check("Mirror Universe Intrusion", || {
        let mut g = table(&d, 1);
        for c in [CUB, big] {
            put(&mut g, 1, c);
        }
        cast(&mut g, n("Mirror"), plain());
        assert_eq!(tokens(&g, 0), [(6, 6)], "{:?}", g.log);
        assert!(g.perms.last().unwrap().has(MENACE) && g.perms.last().unwrap().has(REACH));
        let mut g = table(&d, 2);
        for c in [CUB, big] {
            put(&mut g, 1, c);
        }
        put(&mut g, 0, borg);
        cast(&mut g, n("Mirror"), CastOpts { kicker: true, ..plain() });
        let mut t = tokens(&g, 0);
        t.sort();
        assert_eq!(t, [(2, 2), (6, 6)], "{:?}", g.log);
        assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.has(MENACE)));
    });
    cards.check("Dominion Infiltration", || {
        let mut g = table(&d, 3);
        for c in [CUB, big, borg] {
            put(&mut g, 1, c);
        }
        put(&mut g, 0, big);
        cast(&mut g, n("Dominion"), CastOpts { x: Some(2), ..plain() });
        let made: Vec<_> = g.perms.iter().filter(|x| x.is_token()).collect();
        assert_eq!(made.len(), 2, "{:?}", g.log);
        assert!(made.iter().all(|x| x.ctrl == 0 && x.has(HASTE)));
        assert!(made.iter().all(|x| ["klingon", "elf", "officer"].iter().all(|k| x.subtypes.iter().any(|s| s == k))));
        g.sacrifice_end_step_tokens();
        g.run_pending();
        assert_eq!((tokens(&g, 0).len(), count(&g, 1, big)), (0, 1));
    });
    cards.done();
}

/// Player 1 casts card `c` from the hand, with lands of every colour.
fn foe_casts(g: &mut Game, c: u16) -> bool {
    for land in (0..5).cycle().take(15) {
        put(g, 1, land);
    }
    g.active = 1;
    g.ext.step = Step::Main1;
    g.players[1].hand = vec![c];
    let ok = g.cast(1, Src::Hand(0), plain());
    g.run_pending();
    g.sba();
    ok
}

#[test]
fn choices_kept_and_counterspells() {
    let names = [
        "Nyota Uhura, Communications",
        "Kai Winn, Faithless Leader",
        "Highly Illogical",
        "Nog, Ambitious Cadet",
        "Deep Space 9",
        "Mugato",
        "Vulcan Mind-Meld",
        "Wesley Crusher, Starfleet Cadet",
        "U.S.S. Discovery, at Black Alert",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let (big, spell, kai, costly) = (n("Mugato"), n("Vulcan"), n("Kai"), n("U.S.S. Disc"));
    let mut cards = Cards::default();
    cards.check("Nyota Uhura, Communications", || {
        for (seen, casts, draws) in [(CUB, RITE, 1), (CUB, CUB, 1), (CUB, big, 0), (big, big, 1), (big, CUB, 0)] {
            let mut g = table(&d, 1);
            put(&mut g, 1, seen);
            cast(&mut g, n("Nyota"), plain());
            // Chosen as she entered: what comes later doesn't change it.
            for _ in 0..3 {
                put(&mut g, 1, spell);
            }
            assert!(foe_casts(&mut g, casts), "{:?}", g.log);
            assert_eq!((drawn(&g, 0), drawn(&g, 1)), (draws, 0), "{seen} {casts}: {:?}", g.log);
        }
        // Her controller's own spells don't count.
        let mut g = table(&d, 3);
        put(&mut g, 1, CUB);
        cast(&mut g, n("Nyota"), plain());
        cast(&mut g, CUB, plain());
        assert_eq!(drawn(&g, 0), 0);
    });
    cards.check("Kai Winn, Faithless Leader", || {
        for (casts, loses) in [(CUB, -3), (RITE, 0)] {
            let mut g = table(&d, 1);
            put(&mut g, 1, CUB);
            cast(&mut g, n("Kai"), plain());
            assert!(foe_casts(&mut g, casts), "{:?}", g.log);
            assert_eq!((life(&g, 0), life(&g, 1)), (0, loses), "{casts}: {:?}", g.log);
        }
    });
    cards.check("Highly Illogical", || {
        for (islands, what, stopped) in [(2, kai, true), (2, big, false), (3, big, false), (4, big, true), (4, kai, true)] {
            let mut g = table(&d, 3);
            for _ in 0..islands {
                put(&mut g, 1, 2);
            }
            put(&mut g, 0, CUB);
            g.players[0].hand = vec![what];
            g.players[1].hand = vec![n("Highly")];
            assert!(g.cast(0, Src::Hand(0), plain()));
            g.run_pending();
            assert_eq!(g.players[1].hand.is_empty(), stopped, "{islands} {what}: {:?}", g.log);
            assert_eq!(g.players[0].graveyard.contains(&what), stopped, "{islands} {what}: {:?}", g.log);
            if stopped && what == big {
                assert_eq!(g.perms.iter().filter(|x| x.ctrl == 1 && x.tapped).count(), 4, "kicked");
            }
        }
    });
    cards.check("Nog, Ambitious Cadet", || {
        let mut g = table(&d, 2);
        let nog = put(&mut g, 0, n("Nog"));
        assert!(has(&g, nog, MENACE));
        // (Without the simulator's own notes of what he gained.)
        let subs = |g: &Game| -> Vec<String> {
            perm(g, nog).subtypes.iter().filter(|s| !s.contains(':')).cloned().collect()
        };
        let scout = ability_of(&g, nog, |a| a.text.contains("if ~ is a rogue"));
        let officer = ability_of(&g, nog, |a| a.text.contains("if ~ is a scout"));
        g.activate(0, nog, officer);
        g.run_pending();
        assert_eq!((pt(&g, nog), subs(&g)), ((2, 2), vec!["ferengi".to_string(), "rogue".to_string()]), "not a Scout yet");
        untap(&mut g);
        assert!(g.activate(0, nog, scout));
        g.run_pending();
        g.recalc();
        assert_eq!((pt(&g, nog), subs(&g)), ((3, 4), vec!["ferengi".to_string(), "scout".to_string()]), "{:?}", g.log);
        assert!(has(&g, nog, MENACE));
        // It lasts, and tapping it surveils.
        g.cleanup(0);
        g.ext.step = Step::Main1;
        assert_eq!(pt(&g, nog), (3, 4));
        untap(&mut g);
        surveils(&mut g, 2, |g| {
            g.became_tapped(nog);
            g.run_pending();
        });
        untap(&mut g);
        let more = |g: &Game| (g.land_drops(0), g.rules[0] & R_LANDS_FROM_GY != 0);
        assert_eq!(more(&g), (1, false));
        assert!(g.activate(0, nog, officer));
        g.run_pending();
        g.recalc();
        assert_eq!((pt(&g, nog), subs(&g)), ((3, 4), vec!["ferengi".to_string(), "officer".to_string()]), "{:?}", g.log);
        assert_eq!(more(&g), (2, true));
    });
    cards.check("Deep Space 9", || {
        let mut g = table(&d, 2);
        library(&mut g, 0, &[RITE, CUB, spell, 0, big]);
        let ds9 = put(&mut g, 0, n("Deep"));
        g.run_pending();
        assert_eq!((count(&g, 0, big), count(&g, 0, CUB), g.players[0].library.to_vec()), (1, 1, vec![RITE]), "{:?}", g.log);
        assert_eq!(g.players[0].exile, [spell]);
        let cub = g.perms.iter().find(|x| x.card == Some((0, CUB))).unwrap().id;
        set(&mut g, ds9, |x| x.other_counters = 8);
        assert_eq!((pt(&g, cub), perm(&g, ds9).is_creature()), ((2, 2), false));
        set(&mut g, ds9, |x| x.other_counters = 9);
        assert_eq!((pt(&g, cub), perm(&g, ds9).is_creature()), ((5, 5), false), "no power to be one");
        library(&mut g, 0, &[0, RITE, RITE, RITE, CUB]);
        phase(&mut g, 0, Phase::Upkeep);
        assert_eq!((count(&g, 0, CUB), g.players[0].exile.len()), (2, 4), "{:?}", g.log);
    });
    cards.check("Wesley Crusher, Starfleet Cadet", || {
        let wes = n("Wesley");
        // Return a small creature; draw two and discard two.
        MODES.with(|v| *v.borrow_mut() = vec![vec![1, 3]]);
        let mut g = table(&d, 2);
        put(&mut g, 1, big);
        let small = put(&mut g, 1, CUB);
        g.players[0].hand = vec![0, 0, 0];
        cast(&mut g, wes, plain());
        assert!(g.idx(small).is_none() && count(&g, 1, big) == 1, "{:?}", g.log);
        assert_eq!((drawn(&g, 0), g.players[0].hand.len(), g.players[0].graveyard.len()), (2, 3, 2), "{:?}", g.log);
        // Can't be blocked this turn.
        MODES.with(|v| *v.borrow_mut() = vec![vec![2, 3]]);
        let mut g = table(&d, 2);
        let mine = put(&mut g, 0, big);
        let foe = put(&mut g, 1, big);
        cast(&mut g, wes, plain());
        assert!(!g.can_block(g.idx(foe).unwrap(), g.idx(mine).unwrap()), "{:?}", g.log);
        MODES.with(|v| v.borrow_mut().clear());
        // Counter target noncreature spell unless its controller pays {2}, and one more.
        for (spare, stopped) in [(1, true), (2, false)] {
            let mut g = table(&d, 0);
            for _ in 0..5 + spare {
                put(&mut g, 0, 0);
            }
            for _ in 0..4 {
                put(&mut g, 1, 2);
            }
            let cub = put(&mut g, 0, CUB);
            g.players[1].hand = vec![wes, 0, 0];
            g.players[0].hand = vec![costly];
            assert!(g.cast(0, Src::Hand(0), plain()), "{:?}", g.log);
            g.run_pending();
            g.sba();
            assert_eq!(count(&g, 1, wes) == 1, stopped, "{spare}: {:?}", g.log);
            assert_eq!(g.players[0].graveyard.contains(&costly) && count(&g, 0, costly) == 0, stopped, "{spare}: {:?}", g.log);
            if stopped {
                let bounced = g.idx(cub).is_none() as usize;
                let drew = (drawn(&g, 1) == 2) as usize;
                let hidden = g.perms.iter().any(|x| x.has(UNBLOCKABLE)) as usize;
                assert_eq!(bounced + drew + hidden, 1, "one other mode: {:?}", g.log);
            }
        }
        // Not a creature spell.
        let mut g = table(&d, 2);
        for _ in 0..4 {
            put(&mut g, 1, 2);
        }
        g.players[1].hand = vec![wes];
        g.players[0].hand = vec![big];
        assert!(g.cast(0, Src::Hand(0), plain()));
        g.run_pending();
        assert_eq!((count(&g, 0, big), count(&g, 1, wes)), (1, 0), "{:?}", g.log);
    });
    cards.done();
}

#[test]
fn cards_played_from_exile_and_copies() {
    let names = [
        "Zero, Incorporeal Sensate",
        "Vulcan Mind-Meld",
        "Dominion Saboteur",
        "Mugato",
        "The Holodeck",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let big = n("Mugato");
    let from_exile = |g: &mut Game, p: usize, r: CardRef| {
        g.active = p;
        g.ext.step = Step::Main1;
        let k = g.players[p].playable.iter().position(|x| x.card == r).unwrap();
        let ok = g.cast(p, Src::Exile(k), plain());
        g.run_pending();
        g.sba();
        ok
    };
    let mut cards = Cards::default();
    cards.check("Zero, Incorporeal Sensate", || {
        for (lands, ok) in [(3, false), (4, true)] {
            let mut g = table(&d, 1);
            g.players[1].hand = vec![0, CUB];
            cast(&mut g, n("Zero"), plain());
            assert!(has(&g, g.perms.last().unwrap().id, LIFELINK));
            assert_eq!((g.players[1].hand.clone(), g.players[1].exile.clone()), (vec![0], vec![CUB]), "{:?}", g.log);
            assert!(g.players[0].playable.is_empty(), "its owner's to play");
            for _ in 0..lands {
                put(&mut g, 1, 0);
            }
            // It stays so, turn after turn.
            for _ in 0..3 {
                g.cleanup(1);
            }
            assert_eq!(from_exile(&mut g, 1, (1, CUB)), ok, "{lands}: {:?}", g.log);
            assert_eq!((count(&g, 1, CUB), g.players[1].exile.len()), (ok as usize, !ok as usize));
            assert_eq!(g.ext.later.taxed.is_empty(), ok, "only while it's exiled");
        }
        // Nothing but lands there.
        let mut g = table(&d, 1);
        g.players[1].hand = vec![0];
        cast(&mut g, n("Zero"), plain());
        assert_eq!((g.players[1].hand.len(), g.players[1].exile.len()), (1, 0));
    });
    cards.check("Vulcan Mind-Meld", || {
        let mut g = table(&d, 0);
        for _ in 0..12 {
            put(&mut g, 0, 2);
        }
        library(&mut g, 0, &[RITE, big]);
        library(&mut g, 1, &[RITE, CUB, 1]);
        cast(&mut g, n("Vulcan"), plain());
        assert_eq!((g.players[0].exile.clone(), g.players[1].exile.clone()), (vec![big], vec![1, CUB]), "{:?}", g.log);
        assert_eq!((g.players[0].library.len(), g.players[1].library.len()), (1, 1));
        let plays = |g: &Game, p: usize| g.players[p].playable.iter().map(|x| x.card).collect::<Vec<_>>();
        assert_eq!((plays(&g, 0), plays(&g, 1)), (vec![(1, 1), (1, CUB)], vec![(0, big)]));
        // Blue mana for a green creature, turns later.
        for _ in 0..3 {
            g.cleanup(0);
        }
        assert!(from_exile(&mut g, 0, (1, CUB)), "{:?}", g.log);
        assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.card == Some((1, CUB))).count(), 1);
        for _ in 0..5 {
            put(&mut g, 1, 2);
        }
        assert!(from_exile(&mut g, 1, (0, big)), "{:?}", g.log);
        assert_eq!(g.perms.iter().filter(|x| x.ctrl == 1 && x.card == Some((0, big))).count(), 1);
    });
    cards.check("Dominion Saboteur", || {
        let mut g = table(&d, 2);
        let sab = n("Dominion");
        let foe = put(&mut g, 1, big);
        set(&mut g, foe, |x| {
            x.counters = 2;
            x.other_counters = 1;
        });
        cast(&mut g, sab, plain());
        let copy = g.perms.last().unwrap();
        assert_eq!((copy.ctrl, copy.counters, copy.other_counters), (0, 2, 1), "{:?}", g.log);
        assert_eq!((pt(&g, copy.id), copy.has(REACH)), ((8, 8), true));
        // Dead, it is itself again.
        let id = copy.id;
        kill(&mut g, id);
        assert_eq!(g.players[0].graveyard, [sab]);
        // Alone, it's a 3/3.
        let mut g = table(&d, 2);
        cast(&mut g, sab, plain());
        let x = g.perms.last().unwrap().id;
        assert_eq!(pt(&g, x), (3, 3));
        // A legend's copy isn't legendary, and what it does on entering happens.
        let mut g = table(&d, 2);
        g.players[1].hand = vec![CUB];
        let zero = put(&mut g, 1, n("Zero"));
        g.pending.clear();
        set(&mut g, zero, |x| x.counters = 3);
        cast(&mut g, sab, plain());
        let x = g.perms.last().unwrap();
        assert!(x.is(T_ARTIFACT) && x.counters == 3 && !x.is(T_LEGENDARY) && g.players[1].exile == [CUB], "{:?}", g.log);
    });
    cards.check("The Holodeck", || {
        let deck = n("The Holodeck");
        let mut g = table(&d, 2);
        g.players[0].graveyard = vec![RITE, 0, CUB, big];
        assert!(!cast_grave(&mut g, CUB));
        put(&mut g, 0, deck);
        assert!(!cast_grave(&mut g, RITE), "a permanent card");
        g.active = 1;
        g.recalc();
        assert!(!cast_grave(&mut g, CUB), "during your turns");
        g.active = 0;
        assert!(cast_grave(&mut g, CUB), "{:?}", g.log);
        let cub = g.perms.iter().find(|x| x.card == Some((0, CUB))).unwrap();
        assert!(!cub.finality);
        assert!(!cast_grave(&mut g, big), "once");
        assert_eq!(g.rules[0] & R_LANDS_FROM_GY, 0, "a land neither");
        g.cleanup(0);
        g.ext.step = Step::Main1;
        g.recalc();
        assert!(g.rules[0] & R_LANDS_FROM_GY != 0);
        g.play_land_from(0, (true, 1));
        assert_eq!(g.players[0].graveyard, [RITE, big], "the land");
        assert_eq!(g.rules[0] & R_LANDS_FROM_GY, 0);
        untap(&mut g);
        assert!(!cast_grave(&mut g, big), "that was this turn's");
    });
    cards.done();
}

#[test]
fn ships_that_charge_and_attack() {
    let names = [
        "Borg Cube",
        "H.M.S. Bounty, Unlikely Timeship",
        "U.S.S. Enterprise-D, Galaxy-Class",
        "U.S.S. Discovery, at Black Alert",
        "Humpback Whales",
        "Mugato",
        "Tenacious Drone",
    ];
    let d = deck(&names);
    let n = |s: &str| at(&names, s);
    let (big, whales, borg) = (n("Mugato"), n("Humpback"), n("Tenacious"));
    let mut cards = Cards::default();
    cards.check("Borg Cube", || {
        let cube = n("Borg");
        let mut g = table(&d, 2);
        let foe = put(&mut g, 1, CUB);
        g.players[0].hand = vec![cube];
        assert_eq!(g.cast_cost(0, Src::Hand(0), plain()).unwrap().total(), 7);
        put(&mut g, 0, borg);
        put(&mut g, 0, borg);
        put(&mut g, 0, CUB);
        assert_eq!(g.cast_cost(0, Src::Hand(0), plain()).unwrap().total(), 5, "affinity for artifact creatures");
        g.players[0].hand.clear();
        cast(&mut g, cube, plain());
        assert_eq!((g.idx(foe), g.players[1].exile.clone()), (None, vec![CUB]), "{:?}", g.log);
        // Attacking, it assimilates what it exiled.
        let ship = g.perms.iter().find(|x| x.card == Some((0, cube))).unwrap().id;
        set(&mut g, ship, |x| x.other_counters = 12);
        assert!(has(&g, ship, FLYING));
        let drone = g.perms.iter().find(|x| x.card == Some((0, borg))).unwrap().id;
        let cub = g.perms.iter().find(|x| x.card == Some((0, CUB))).unwrap().id;
        assert!(has(&g, drone, FLYING) && !has(&g, cub, FLYING));
        attack(&mut g);
        let took = g.perms.iter().find(|x| x.card == Some((1, CUB))).unwrap_or_else(|| panic!("{:?}", g.log));
        assert_eq!((took.ctrl, took.counters, took.subtypes.clone()), (0, 1, vec!["borg".to_string()]));
        assert!(took.is(T_ARTIFACT) && took.is_creature() && g.players[1].exile.is_empty());
        // With none left there, it exiles another.
        let foe = put(&mut g, 1, big);
        g.cleanup(0);
        attack(&mut g);
        assert!(g.idx(foe).is_none() && g.players[1].exile == [big], "{:?}", g.log);
    });
    cards.check("H.M.S. Bounty, Unlikely Timeship", || {
        for whale in [false, true] {
            let mut g = table(&d, 2);
            library(&mut g, 0, &[0, whales, 0, 0]);
            cast(&mut g, n("H.M.S."), plain());
            assert_eq!((g.players[0].hand.clone(), g.players[0].library.len()), (vec![whales], 3), "{:?}", g.log);
            let ship = g.perms.last().unwrap().id;
            set(&mut g, ship, |x| x.other_counters = 8);
            if whale {
                put(&mut g, 0, whales);
            }
            attack(&mut g);
            assert_eq!(g.players[0].library.len(), 2, "a card: {:?}", g.log);
            assert_eq!(g.players[0].extra_turns, whale as u8, "{:?}", g.log);
            if whale {
                // Once a game.
                g.ext.later.extra_turn = 1;
                g.players[0].extra_turns = 0;
                attack(&mut g);
                assert_eq!((g.players[0].library.len(), g.players[0].extra_turns), (1, 0));
            }
        }
    });
    cards.check("U.S.S. Enterprise-D, Galaxy-Class", || {
        let mut g = table(&d, 2);
        library(&mut g, 0, &[RITE, RITE, RITE, CUB]);
        let ship = put(&mut g, 0, n("U.S.S. Enterprise"));
        let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, big));
        super::trk_tests::station(&mut g, ship, a);
        assert_eq!(perm(&g, ship).other_counters, 2, "{:?}", g.log);
        assert_eq!((g.players[0].exile.clone(), g.players[0].playable.len()), (vec![CUB], 1), "{:?}", g.log);
        super::trk_tests::station(&mut g, ship, b);
        assert_eq!((perm(&g, ship).other_counters, g.players[0].exile.len()), (8, 1), "the first time each turn");
        assert!(has(&g, ship, FLYING) && has(&g, ship, VIGILANCE));
        assert!(g.cast(0, Src::Exile(0), plain()));
        g.run_pending();
        assert_eq!(count(&g, 0, CUB), 2);
        g.cleanup(0);
        assert!(g.players[0].playable.is_empty());
    });
    cards.check("U.S.S. Discovery, at Black Alert", || {
        let mut g = table(&d, 2);
        library(&mut g, 0, &[RITE, RITE, 0, CUB, 0, big, 0]);
        cast(&mut g, n("U.S.S. Discovery"), plain());
        assert_eq!((count(&g, 0, big), g.players[0].library.len()), (1, 6), "mana value 5: {:?}", g.log);
        let ship = g.perms.iter().find(|x| x.card == Some((0, n("U.S.S. Discovery")))).unwrap().id;
        set(&mut g, ship, |x| x.other_counters = 6);
        attack(&mut g);
        assert_eq!((count(&g, 0, CUB), g.players[0].library.len(), g.players[0].exile.len()), (1, 5, 0), "{:?}", g.log);
    });
    cards.done();
}
