//! Where this frame drew everything on the table, so that animations know where a card
//! flies from and to.

use eframe::egui::{Rect, TextureId, Color32};
use std::collections::HashMap;

/// One player's places.
#[derive(Debug, Clone, Default)]
pub struct SeatAnchors {
    /// The whole area.
    pub mat: Option<Rect>,
    pub life: Option<Rect>,
    pub library: Option<Rect>,
    pub graveyard: Option<Rect>,
    pub exile: Option<Rect>,
    pub command: Option<Rect>,
    /// Their hand: yours along the bottom, a bot's card backs.
    pub hand: Option<Rect>,
}

/// What a permanent looks like, also after it left.
#[derive(Debug, Clone, Default)]
pub struct Look {
    pub name: String,
    /// Its picture, once downloaded.
    pub image: Option<TextureId>,
    /// The part of the picture the table shows of it (none: the whole card).
    pub tile: Option<Rect>,
    /// Its frame's colour, for when there is none.
    pub color: Color32,
    pub power: i32,
    pub creature: bool,
    pub land: bool,
}

#[derive(Debug, Clone)]
pub struct Anchors {
    /// Every permanent's card; one that left keeps its last place for a while.
    pub perms: HashMap<u32, Rect>,
    pub looks: HashMap<u32, Look>,
    /// Your hand: the engine's slot, the card's name, its place.
    pub hand: Vec<(usize, String, Rect)>,
    /// The stack, bottom first.
    pub stack: Vec<Rect>,
    pub seats: Vec<SeatAnchors>,
    pub table: Rect,
}

impl Default for Anchors {
    fn default() -> Self {
        Anchors {
            perms: HashMap::new(),
            looks: HashMap::new(),
            hand: Vec::new(),
            stack: Vec::new(),
            seats: Vec::new(),
            table: Rect::NOTHING,
        }
    }
}

impl Anchors {
    /// Starts a frame: what is drawn again is noted again. Places of permanents stay, so
    /// one that just left can still be animated; a new game clears them.
    pub fn begin(&mut self, seats: usize, table: Rect) {
        self.table = table;
        self.hand.clear();
        self.stack.clear();
        self.seats = vec![SeatAnchors::default(); seats];
    }

    /// Forgets permanents that aren't in play (`here`) once there are many.
    pub fn trim(&mut self, here: impl Fn(u32) -> bool) {
        if self.perms.len() > 400 {
            self.perms.retain(|id, _| here(*id));
            self.looks.retain(|id, _| here(*id));
        }
    }
}
