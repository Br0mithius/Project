//! The app's sounds, one recipe each. They share a key (D minor, the music's), so bells and
//! horns never clash with what is playing underneath.

use super::synth::{Mix, Pcm, env, note};

/// Which colour a spell sounds like.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hue {
    White,
    Blue,
    Black,
    Red,
    Green,
    Colorless,
    Gold,
}

impl Hue {
    /// From colour bits (white 1, blue 2, black 4, red 8, green 16).
    pub fn of(bits: u8) -> Hue {
        match bits & 31 {
            0 => Hue::Colorless,
            1 => Hue::White,
            2 => Hue::Blue,
            4 => Hue::Black,
            8 => Hue::Red,
            16 => Hue::Green,
            _ => Hue::Gold,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    // Around the app.
    Click,
    ToggleOn,
    ToggleOff,
    /// The game asks you something out of turn (a response, a choice).
    Ask,
    // Cards.
    Draw,
    Shuffle,
    /// A land touches the table.
    Land,
    Cast(Hue),
    Resolve,
    Countered,
    /// An ability goes on the stack.
    Trigger,
    /// A creature or other permanent touches the table.
    Enter,
    EnterBig,
    Token,
    /// The commander's entrance: its approach, then its landing.
    CommanderRise,
    CommanderLand,
    Tap,
    Untap,
    Counters,
    ToHand,
    // Fighting.
    Attack,
    Block,
    /// Something swings through the air; `Hit`, `HitBig` are it landing.
    Whoosh,
    Hit,
    HitBig,
    Death,
    Exile,
    LifeGain,
    LifeLoss,
    // The game.
    YourTurn,
    OtherTurn,
    PlayerOut,
    Win,
    Lose,
}

impl Sfx {
    pub const ALL: [Sfx; 40] = {
        use Sfx::*;
        [
            Click, ToggleOn, ToggleOff, Ask, Draw, Shuffle, Land, Cast(Hue::White), Cast(Hue::Blue),
            Cast(Hue::Black), Cast(Hue::Red), Cast(Hue::Green), Cast(Hue::Colorless), Cast(Hue::Gold),
            Resolve, Countered, Trigger, Enter, EnterBig, Token, CommanderRise, CommanderLand, Tap,
            Untap, Counters, ToHand, Attack, Block, Whoosh, Hit, HitBig, Death, Exile, LifeGain,
            LifeLoss, YourTurn, OtherTurn, PlayerOut, Win, Lose,
        ]
    };

    /// How loud it is at its loudest, 0 to 1: buttons far below the fighting.
    fn level(self) -> f32 {
        use Sfx::*;
        match self {
            Click => 0.13,
            ToggleOn | ToggleOff => 0.13,
            Tap | Untap => 0.14,
            Trigger | ToHand => 0.2,
            Draw | Shuffle | Resolve | Counters | OtherTurn => 0.26,
            Ask => 0.18,
            Token => 0.28,
            Whoosh | Exile => 0.32,
            Land | Enter | LifeGain | Countered => 0.42,
            // (Dark sounds need more height to be as loud as bright ones.)
            Cast(Hue::Black | Hue::Red) => 0.6,
            Cast(Hue::White | Hue::Gold) | Attack => 0.32,
            Cast(_) | Block | YourTurn => 0.42,
            Death | LifeLoss | Hit => 0.5,
            CommanderRise => 0.45,
            EnterBig | PlayerOut | Lose | Win => 0.62,
            HitBig | CommanderLand => 0.75,
        }
    }

    /// How much its pitch may wander from one play to the next, so that a row of the same
    /// sound isn't a machine gun. Tuned sounds stay in tune.
    pub fn wander(self) -> f32 {
        use Sfx::*;
        match self {
            Draw | Shuffle | Land | Enter | EnterBig | Tap | Untap | ToHand | Attack | Block | Whoosh | Hit
            | HitBig | Death => 0.07,
            Click => 0.03,
            _ => 0.0,
        }
    }

    pub fn make(self) -> Pcm {
        use Sfx::*;
        let m = match self {
            Click => {
                let mut m = Mix::new(0.09, 1);
                m.sweep(0.0, env(0.001, 0.0, 0.05), 1500.0, 620.0, 0.03, 0.8, 0.0);
                m.air(0.0, env(0.0005, 0.0, 0.02), 3600.0, 2600.0, 1.0, 0.8, 0.0);
                m
            }
            ToggleOn | ToggleOff => {
                let mut m = Mix::new(0.2, 2);
                let (a, b) = if self == ToggleOn { (74.0, 81.0) } else { (81.0, 74.0) };
                m.tone(0.0, env(0.002, 0.0, 0.08), note(a), 0.6, 0.0);
                m.tone(0.06, env(0.002, 0.0, 0.12), note(b), 0.7, 0.0);
                m
            }
            Ask => {
                let mut m = Mix::new(1.1, 3);
                m.bell(0.0, 0.7, note(81.0), 2.0, 0.8, 0.6, -0.15);
                m.bell(0.13, 0.9, note(86.0), 2.0, 0.8, 0.6, 0.15);
                m.room(0.25, 1.0);
                m
            }
            Draw => {
                let mut m = Mix::new(0.32, 4);
                // The card sliding off the pile, then its edge snapping free.
                m.air(0.0, env(0.07, 0.02, 0.24), 1700.0, 5200.0, 1.1, 0.8, 0.0);
                m.air(0.02, env(0.05, 0.0, 0.16), 700.0, 1500.0, 0.8, 0.35, 0.0);
                m.air(0.15, env(0.001, 0.0, 0.035), 3300.0, 2200.0, 1.4, 1.3, 0.1);
                m
            }
            ToHand => {
                let mut m = Mix::new(0.3, 5);
                m.air(0.0, env(0.05, 0.02, 0.26), 4200.0, 1500.0, 1.1, 0.8, 0.0);
                m
            }
            Shuffle => {
                let mut m = Mix::new(0.95, 6);
                for k in 0..22 {
                    let x = k as f32 / 21.0;
                    // Two halves falling together, faster in the middle.
                    let t = 0.55 * (x + 0.12 * (x * std::f32::consts::TAU).sin());
                    let pan = if k % 2 == 0 { -0.35 } else { 0.35 };
                    m.air(t, env(0.001, 0.0, 0.035), 2300.0 + 900.0 * x, 1700.0, 1.5, 0.6 + 0.4 * x, pan);
                }
                m.air(0.6, env(0.08, 0.02, 0.3), 1500.0, 3400.0, 0.9, 0.55, 0.0);
                m
            }
            Land => {
                let mut m = Mix::new(1.1, 7);
                m.sweep(0.0, env(0.001, 0.0, 0.26), 150.0, 62.0, 0.08, 1.0, 0.0);
                m.struck(0.0, 0.2, 230.0, &[1.0, 1.72, 2.63, 4.1], 0.7, 0.0);
                m.air(0.0, env(0.001, 0.0, 0.12), 1800.0, 500.0, 0.8, 1.4, 0.0);
                m.crackle(0.02, 0.25, 9, 500.0, 1600.0, 0.35);
                m.bell(0.02, 0.9, note(62.0), 2.0, 0.6, 0.16, -0.2);
                m.bell(0.05, 0.9, note(69.0), 2.0, 0.6, 0.12, 0.2);
                m.room(0.22, 0.9);
                m
            }
            Cast(h) => return cast(h),
            Resolve => {
                let mut m = Mix::new(0.9, 9);
                m.bell(0.0, 0.7, note(74.0), 3.0, 0.7, 0.6, -0.1);
                m.bell(0.03, 0.7, note(81.0), 2.0, 0.5, 0.35, 0.1);
                m.room(0.3, 0.9);
                m
            }
            Trigger => {
                let mut m = Mix::new(0.6, 10);
                m.bell(0.0, 0.35, note(86.0), 1.5, 1.2, 0.5, 0.0);
                m.air(0.0, env(0.03, 0.0, 0.18), 3000.0, 6500.0, 2.0, 0.3, 0.0);
                m.room(0.25, 0.6);
                m
            }
            Countered => {
                let mut m = Mix::new(1.0, 11);
                // The spell's glow sucked in, then snuffed.
                m.air(0.0, env(0.2, 0.0, 0.26), 700.0, 4200.0, 1.6, 0.9, 0.0);
                m.sweep(0.21, env(0.002, 0.0, 0.42), 760.0, 95.0, 0.25, 0.8, 0.0);
                m.struck(0.21, 0.4, 1480.0, &[1.0, 1.47, 2.09, 2.56], 0.3, 0.0);
                m.crackle(0.23, 0.3, 14, 2600.0, 7000.0, 0.4);
                m.room(0.25, 0.8);
                m
            }
            Enter => {
                let mut m = Mix::new(0.6, 12);
                m.sweep(0.0, env(0.001, 0.0, 0.2), 170.0, 78.0, 0.06, 1.0, 0.0);
                m.air(0.0, env(0.001, 0.0, 0.09), 2600.0, 900.0, 0.8, 1.8, 0.0);
                m.struck(0.0, 0.14, 420.0, &[1.0, 1.6, 2.4], 0.55, 0.0);
                m.room(0.18, 0.5);
                m
            }
            EnterBig => {
                let mut m = Mix::new(1.4, 13);
                m.sweep(0.0, env(0.001, 0.03, 0.6), 130.0, 41.0, 0.12, 1.2, 0.0);
                m.air(0.0, env(0.001, 0.0, 0.2), 2200.0, 400.0, 0.7, 2.0, 0.0);
                m.air(0.03, env(0.02, 0.05, 0.7), 260.0, 90.0, 0.7, 0.9, 0.0);
                m.crackle(0.04, 0.55, 18, 300.0, 1300.0, 0.4);
                m.drive(1.4);
                m.room(0.3, 1.2);
                m
            }
            Token => {
                let mut m = Mix::new(0.7, 14);
                m.sweep(0.0, env(0.002, 0.0, 0.1), 330.0, 620.0, 0.06, 0.8, 0.0);
                m.bell(0.05, 0.4, note(81.0), 2.0, 0.6, 0.3, -0.2);
                m.bell(0.09, 0.5, note(86.0), 2.0, 0.6, 0.25, 0.2);
                m.room(0.22, 0.6);
                m
            }
            CommanderRise => {
                let mut m = Mix::new(0.95, 15);
                m.air(0.0, env(0.42, 0.0, 0.62), 300.0, 5200.0, 0.8, 0.7, 0.0);
                for (n, pan) in [(38.0, 0.0), (45.0, -0.3), (50.0, 0.3)] {
                    m.horn(0.0, env(0.4, 0.05, 0.85), note(n), 7.0, 0.3, pan);
                }
                m.room(0.3, 1.2);
                m
            }
            CommanderLand => {
                let mut m = Mix::new(3.0, 16);
                m.sweep(0.0, env(0.001, 0.05, 1.1), 120.0, 36.0, 0.16, 1.5, 0.0);
                m.struck(0.0, 1.0, note(38.0), &[1.0, 1.5, 1.99, 2.44], 0.6, 0.0);
                m.air(0.0, env(0.002, 0.0, 0.3), 2600.0, 300.0, 0.6, 1.1, 0.0);
                // Brass and a struck cymbal over it.
                for (n, pan) in [(50.0, 0.0), (57.0, -0.4), (62.0, 0.4), (65.0, -0.2), (69.0, 0.25)] {
                    m.horn(0.01, env(0.03, 0.35, 1.9), note(n), 9.0, 0.2, pan);
                }
                m.air(0.0, env(0.004, 0.0, 1.6), 7200.0, 5200.0, 0.6, 0.35, 0.3);
                m.drive(1.1);
                m.room(0.35, 2.0);
                m
            }
            Tap | Untap => {
                let mut m = Mix::new(0.16, 17);
                let (f0, f1) = if self == Tap { (900.0, 520.0) } else { (560.0, 980.0) };
                m.sweep(0.0, env(0.001, 0.0, 0.06), f0, f1, 0.04, 0.7, 0.0);
                m.air(0.0, env(0.015, 0.0, 0.09), 2400.0, 3400.0, 1.0, 0.7, 0.0);
                m
            }
            Counters => {
                let mut m = Mix::new(0.9, 18);
                for (k, n) in [69.0, 74.0, 81.0].into_iter().enumerate() {
                    m.pluck(k as f32 * 0.07, 0.6, note(n), 0.6, 0.6, k as f32 * 0.25 - 0.25);
                }
                m.room(0.25, 0.7);
                m
            }
            Attack => {
                let mut m = Mix::new(1.0, 19);
                // A blade leaving its sheath, ringing at the end.
                m.air(0.0, env(0.14, 0.02, 0.32), 2300.0, 6400.0, 3.0, 0.8, 0.0);
                m.struck(0.13, 0.7, 2350.0, &[1.0, 1.51, 2.27, 2.93, 3.71], 0.2, 0.1);
                m.sweep(0.0, env(0.05, 0.0, 0.3), 90.0, 140.0, 0.25, 0.3, 0.0);
                m.room(0.22, 0.8);
                m
            }
            Block => {
                let mut m = Mix::new(1.0, 20);
                m.struck(0.0, 0.6, 520.0, &[1.0, 2.17, 3.31, 4.83, 6.54], 0.5, 0.0);
                m.air(0.0, env(0.001, 0.0, 0.05), 3800.0, 2200.0, 0.8, 1.2, 0.0);
                m.sweep(0.0, env(0.001, 0.0, 0.16), 210.0, 95.0, 0.05, 0.9, 0.0);
                m.room(0.22, 0.7);
                m
            }
            Whoosh => {
                let mut m = Mix::new(0.42, 21);
                m.air(0.0, env(0.16, 0.02, 0.22), 420.0, 2600.0, 1.2, 1.0, -0.2);
                m.air(0.13, env(0.05, 0.0, 0.24), 2600.0, 500.0, 1.2, 0.9, 0.2);
                m
            }
            Hit => {
                let mut m = Mix::new(0.6, 22);
                m.sweep(0.0, env(0.001, 0.01, 0.2), 210.0, 58.0, 0.07, 1.2, 0.0);
                m.air(0.0, env(0.001, 0.0, 0.12), 3400.0, 900.0, 0.7, 2.4, 0.0);
                m.drive(1.8);
                m.room(0.16, 0.5);
                m
            }
            HitBig => {
                let mut m = Mix::new(1.5, 23);
                m.sweep(0.0, env(0.001, 0.05, 0.7), 190.0, 38.0, 0.14, 1.5, 0.0);
                m.air(0.0, env(0.001, 0.02, 0.22), 3000.0, 240.0, 0.6, 1.5, 0.0);
                m.air(0.02, env(0.01, 0.08, 0.8), 420.0, 80.0, 0.7, 1.0, 0.0);
                m.crackle(0.05, 0.7, 20, 400.0, 2400.0, 0.45);
                m.drive(2.0);
                m.room(0.25, 1.1);
                m
            }
            Death => {
                let mut m = Mix::new(1.2, 24);
                m.sweep(0.0, env(0.004, 0.0, 0.55), 240.0, 48.0, 0.4, 0.8, 0.0);
                m.sweep(0.0, env(0.004, 0.0, 0.45), 254.0, 45.0, 0.4, 0.5, 0.0);
                // Falling to ash.
                m.air(0.05, env(0.08, 0.05, 0.75), 2600.0, 420.0, 0.8, 0.6, 0.0);
                m.crackle(0.1, 0.6, 24, 1200.0, 5200.0, 0.3);
                m.room(0.3, 1.0);
                m
            }
            Exile => {
                let mut m = Mix::new(1.3, 25);
                m.air(0.0, env(0.4, 0.0, 0.75), 900.0, 7600.0, 1.6, 0.7, 0.0);
                for (k, n) in [74.0, 77.0, 81.0, 86.0].into_iter().enumerate() {
                    m.tone(0.05 + 0.09 * k as f32, env(0.12, 0.0, 0.6), note(n), 0.25, k as f32 * 0.3 - 0.45);
                }
                m.room(0.45, 1.3);
                m
            }
            LifeGain => {
                let mut m = Mix::new(1.5, 26);
                for (k, n) in [65.0, 69.0, 72.0, 77.0].into_iter().enumerate() {
                    m.bell(0.075 * k as f32, 0.9, note(n), 2.0, 0.6, 0.5, k as f32 * 0.25 - 0.4);
                }
                m.air(0.0, env(0.2, 0.0, 0.8), 3200.0, 7000.0, 1.2, 0.14, 0.0);
                m.room(0.35, 1.2);
                m
            }
            LifeLoss => {
                let mut m = Mix::new(1.1, 27);
                for (t, g) in [(0.0, 1.0), (0.17, 0.75)] {
                    m.sweep(t, env(0.003, 0.02, 0.26), 105.0, 46.0, 0.09, g, 0.0);
                    m.air(t, env(0.002, 0.0, 0.08), 1300.0, 500.0, 0.8, 1.3 * g, 0.0);
                }
                m.horn(0.0, env(0.02, 0.05, 0.7), note(62.0), 4.0, 0.3, -0.3);
                m.horn(0.0, env(0.02, 0.05, 0.7), note(63.0), 4.0, 0.22, 0.3);
                m.room(0.22, 0.8);
                m
            }
            YourTurn => {
                let mut m = Mix::new(2.4, 28);
                for (k, n) in [62.0, 69.0, 74.0].into_iter().enumerate() {
                    let t = 0.11 * k as f32;
                    m.horn(t, env(0.03, 0.1, 1.1), note(n), 6.0, 0.24, k as f32 * 0.3 - 0.3);
                    m.bell(t, 1.4, note(n + 12.0), 2.0, 0.7, 0.3, 0.3 - k as f32 * 0.3);
                }
                m.sweep(0.0, env(0.002, 0.0, 0.7), 80.0, 73.4, 0.3, 0.6, 0.0);
                m.room(0.4, 1.8);
                m
            }
            OtherTurn => {
                let mut m = Mix::new(1.1, 29);
                m.sweep(0.0, env(0.002, 0.0, 0.4), 116.0, 73.4, 0.1, 1.0, 0.0);
                m.bell(0.0, 0.7, note(69.0), 2.0, 0.6, 0.55, 0.0);
                m.room(0.3, 1.0);
                m
            }
            PlayerOut => {
                let mut m = Mix::new(3.2, 30);
                m.struck(0.0, 2.8, note(38.0), &[1.0, 1.48, 2.01, 2.74, 3.76, 5.1], 0.6, 0.0);
                m.sweep(0.0, env(0.002, 0.05, 1.0), 90.0, 36.7, 0.2, 1.0, 0.0);
                m.air(0.0, env(0.004, 0.0, 1.2), 2400.0, 500.0, 0.6, 1.0, 0.0);
                m.struck(0.0, 1.8, note(62.0), &[1.0, 1.48, 2.76], 0.3, 0.0);
                m.room(0.45, 2.2);
                m
            }
            Win => {
                let mut m = Mix::new(5.0, 31);
                // D, A, D, then a bright D major: the only major chord in the game.
                for (t, n, len) in [(0.0, 62.0, 0.5), (0.2, 69.0, 0.5), (0.4, 74.0, 0.6)] {
                    m.horn(t, env(0.02, 0.08, len), note(n), 8.0, 0.4, 0.0);
                    m.sweep(t, env(0.002, 0.0, 0.3), 120.0, 73.4, 0.08, 0.7, 0.0);
                }
                for (k, n) in [50.0, 57.0, 62.0, 66.0, 69.0, 74.0, 78.0].into_iter().enumerate() {
                    let pan = [0.0, -0.4, 0.4, -0.25, 0.25, 0.0, 0.1][k];
                    m.horn(0.72, env(0.04, 0.9, 3.4), note(n), 8.0, 0.24, pan);
                }
                m.sweep(0.72, env(0.002, 0.05, 1.2), 110.0, 36.7, 0.18, 1.0, 0.0);
                m.air(0.72, env(0.004, 0.0, 2.0), 7600.0, 5600.0, 0.6, 0.3, 0.2);
                for k in 0..10 {
                    let n = [74.0, 78.0, 81.0, 86.0, 90.0][k % 5] + 12.0 * (k / 5) as f32;
                    m.bell(0.9 + 0.09 * k as f32, 1.2, note(n), 2.0, 0.5, 0.12, (k as f32 * 1.7).sin() * 0.6);
                }
                m.room(0.4, 2.4);
                m
            }
            Lose => {
                let mut m = Mix::new(5.0, 32);
                for (k, n) in [69.0, 65.0, 64.0, 62.0].into_iter().enumerate() {
                    let len = if k == 3 { 2.6 } else { 1.0 };
                    m.horn(0.45 * k as f32, env(0.08, 0.2, len), note(n), 3.5, 0.35, 0.0);
                    m.horn(0.45 * k as f32, env(0.08, 0.2, len), note(n - 12.0), 3.0, 0.3, 0.2);
                }
                for (n, pan) in [(38.0, 0.0), (45.0, -0.4), (53.0, 0.4)] {
                    m.horn(1.35, env(0.2, 0.4, 3.2), note(n), 3.0, 0.3, pan);
                }
                m.sweep(1.35, env(0.003, 0.05, 1.4), 80.0, 36.7, 0.3, 1.0, 0.0);
                m.room(0.45, 2.6);
                m
            }
        };
        m.done(self.level())
    }
}

/// A spell leaving the hand: every colour rises for a third of a second, then says its own thing.
fn cast(h: Hue) -> Pcm {
    let mut m = Mix::new(1.7, 40 + h as u32);
    m.air(0.0, env(0.22, 0.02, 0.42), 500.0, 3600.0, 1.0, 0.35, 0.0);
    match h {
        Hue::White => {
            for (k, n) in [74.0, 81.0, 86.0, 93.0].into_iter().enumerate() {
                m.bell(0.14 + 0.05 * k as f32, 1.1, note(n), 2.0, 0.5, 0.4, k as f32 * 0.3 - 0.45);
            }
            m.horn(0.0, env(0.25, 0.1, 0.9), note(62.0), 5.0, 0.14, 0.0);
        }
        Hue::Blue => {
            m.sweep(0.05, env(0.12, 0.1, 0.8), 290.0, 880.0, 0.4, 0.4, -0.2);
            m.sweep(0.12, env(0.12, 0.1, 0.8), 440.0, 1320.0, 0.4, 0.25, 0.2);
            // Drops.
            for (k, f) in [620.0, 980.0, 760.0, 1240.0].into_iter().enumerate() {
                m.sweep(0.2 + 0.08 * k as f32, env(0.003, 0.0, 0.1), f, f * 1.9, 0.06, 0.35, k as f32 * 0.4 - 0.6);
            }
        }
        Hue::Black => {
            for (n, pan) in [(38.0, 0.0), (44.0, -0.3), (50.0, 0.3)] {
                m.horn(0.0, env(0.25, 0.1, 1.1), note(n), 3.5, 0.35, pan);
            }
            m.sweep(0.18, env(0.01, 0.0, 0.8), 300.0, 70.0, 0.6, 0.5, 0.0);
            m.air(0.1, env(0.25, 0.1, 1.0), 900.0, 260.0, 2.0, 0.6, 0.0);
        }
        Hue::Red => {
            m.air(0.06, env(0.16, 0.05, 0.8), 380.0, 1100.0, 0.6, 1.0, 0.0);
            m.sweep(0.12, env(0.06, 0.05, 0.6), 70.0, 130.0, 0.4, 0.7, 0.0);
            m.crackle(0.15, 0.7, 34, 1500.0, 6000.0, 0.55);
            m.drive(1.5);
        }
        Hue::Green => {
            for (k, n) in [50.0, 57.0, 62.0, 69.0].into_iter().enumerate() {
                let t = 0.1 + 0.075 * k as f32;
                m.struck(t, 0.45, note(n), &[1.0, 3.93, 9.2], 0.55, k as f32 * 0.3 - 0.45);
            }
            // Leaves.
            m.crackle(0.05, 0.6, 40, 2600.0, 6500.0, 0.2);
        }
        Hue::Colorless => {
            m.struck(0.16, 1.0, 392.0, &[1.0, 1.41, 2.23, 2.98, 4.07], 0.35, 0.0);
            m.sweep(0.0, env(0.2, 0.02, 0.5), 110.0, 220.0, 0.25, 0.4, 0.0);
        }
        Hue::Gold => {
            for (k, n) in [62.0, 69.0, 74.0, 77.0, 81.0, 86.0].into_iter().enumerate() {
                m.pluck(0.1 + 0.05 * k as f32, 0.9, note(n), 0.7, 0.5, k as f32 * 0.2 - 0.5);
            }
            m.bell(0.4, 1.0, note(86.0), 2.0, 0.6, 0.35, 0.0);
            m.horn(0.0, env(0.25, 0.1, 0.9), note(50.0), 5.0, 0.2, 0.0);
        }
    }
    m.room(0.35, 1.3);
    m.done(Sfx::Cast(h).level())
}
