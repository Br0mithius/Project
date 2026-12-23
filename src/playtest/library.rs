//! A player's library that remembers which of its cards the game has looked at.
//!
//! The playtest lab plays a deck and the same deck with a few cards changed through the same
//! games. A library card nobody has looked at yet can't have changed anything: if the game
//! ended before any changed card was drawn, milled, revealed or searched past, the changed
//! deck's game is the same game, and `lab::one_game` doesn't play it again.
//!
//! So every way to read a card's identity must be noted here. Taking cards off (`pop`,
//! `remove`, `drain`, `split_off`) or looking at the top (`last`) notes those cards; anything
//! that reads the list itself (`Deref`: iterating, indexing) notes every card at once. The
//! few ways that look at no card (`len`, `shuffle`, putting cards in) are written out below.
//! A question about all the cards that has a narrow answer ("is there an Equipment?") can go
//! through `ask`, which notes only the question: a swap of two cards it can't tell apart
//! (`Question::same`) still changes nothing.
//! A new use of the library is therefore safe without knowing any of this, and at worst makes
//! the lab play a game it could have skipped.

use super::compile::{SimCard, T_EQUIPMENT, T_LAND};
use crate::analysis::Rng;
use std::cell::Cell;
use std::ops::{Deref, DerefMut, RangeBounds};

/// A question asked of every card in a library at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Which cards are Equipment.
    Equipment = 1,
    /// Anything about the land cards, nothing about the others but that they aren't lands.
    Lands = 2,
    /// The coloured symbols in the mana costs.
    Pips = 4,
    /// The creature type most of the deck shares (`Player::deck_type`).
    Type = 8,
}

impl Question {
    const ALL: [Question; 4] = [
        Question::Equipment,
        Question::Lands,
        Question::Pips,
        Question::Type,
    ];

    /// Can the question not tell these two cards apart?
    fn same(self, a: &SimCard, b: &SimCard) -> bool {
        match self {
            Question::Equipment => a.is(T_EQUIPMENT) == b.is(T_EQUIPMENT),
            Question::Lands => !a.is(T_LAND) && !b.is(T_LAND),
            Question::Pips => a.cost.pips == b.cost.pips,
            // (Worked out from the whole deck: `lab::Swaps::same_type`.)
            Question::Type => true,
        }
    }
}

/// Which cards (indices into the player's own list) have been looked at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Seen {
    cards: u128,
    all: bool,
    /// The questions asked (`Question`, a bit each).
    asked: u8,
}

impl Seen {
    fn add(&mut self, c: u16) {
        match 1u128.checked_shl(c as u32) {
            Some(bit) => self.cards |= bit,
            None => self.all = true,
        }
    }

    pub fn asked(&self, what: Question) -> bool {
        self.asked & what as u8 != 0
    }

    /// Has this card been looked at?
    pub fn has(&self, c: u16) -> bool {
        self.all || 1u128.checked_shl(c as u32).is_none_or(|bit| self.cards & bit != 0)
    }

    /// Would the game have gone the same with `new` in the place of card `c` (`old`)?
    pub fn same_with(&self, c: u16, old: &SimCard, new: &SimCard) -> bool {
        !self.has(c)
            && Question::ALL
                .iter()
                .all(|&a| !self.asked(a) || a.same(old, new))
    }
}

#[derive(Debug, Default)]
pub struct Library {
    cards: Vec<u16>,
    seen: Cell<Seen>,
}

/// A copy can be played on, and what is looked at there isn't noted here: so copying a
/// library notes every card of it, in both.
impl Clone for Library {
    fn clone(&self) -> Library {
        self.note_all();
        Library {
            cards: self.cards.clone(),
            seen: self.seen.clone(),
        }
    }

    fn clone_from(&mut self, from: &Library) {
        from.note_all();
        self.cards.clone_from(&from.cards);
        self.seen.set(from.seen());
    }
}

impl Library {
    pub fn seen(&self) -> Seen {
        self.seen.get()
    }

    /// Starts over: nothing has been looked at.
    pub fn forget_seen(&mut self) {
        self.seen.set(Seen::default());
    }

    /// The cards, without noting that they were looked at: only for what plays the same
    /// whatever the cards are (comparing the library with an earlier copy of itself).
    pub fn unseen(&self) -> &[u16] {
        &self.cards
    }

    /// The cards, for one question about all of them: the caller must use nothing else.
    pub fn ask(&self, what: Question) -> &[u16] {
        let mut s = self.seen.get();
        s.asked |= what as u8;
        self.seen.set(s);
        &self.cards
    }

    fn note(&self, cards: &[u16]) {
        let mut s = self.seen.get();
        for &c in cards {
            s.add(c);
        }
        self.seen.set(s);
    }

    fn note_all(&self) {
        let mut s = self.seen.get();
        s.all = true;
        self.seen.set(s);
    }

    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    pub fn shuffle(&mut self, rng: &mut Rng) {
        rng.shuffle(&mut self.cards);
    }

    pub fn push(&mut self, c: u16) {
        self.cards.push(c);
    }

    pub fn insert(&mut self, k: usize, c: u16) {
        self.cards.insert(k, c);
    }

    pub fn clear(&mut self) {
        self.cards.clear();
    }

    pub fn truncate(&mut self, n: usize) {
        self.cards.truncate(n);
    }

    pub fn last(&self) -> Option<&u16> {
        let c = self.cards.last()?;
        self.note(&[*c]);
        Some(c)
    }

    pub fn pop(&mut self) -> Option<u16> {
        let c = self.cards.pop()?;
        self.note(&[c]);
        Some(c)
    }

    pub fn remove(&mut self, k: usize) -> u16 {
        let c = self.cards.remove(k);
        self.note(&[c]);
        c
    }

    pub fn split_off(&mut self, k: usize) -> Vec<u16> {
        let off = self.cards.split_off(k);
        self.note(&off);
        off
    }

    pub fn drain(&mut self, r: impl RangeBounds<usize>) -> std::vec::IntoIter<u16> {
        let off: Vec<u16> = self.cards.drain(r).collect();
        self.note(&off);
        off.into_iter()
    }

    /// Every card, as a plain list; the library is left empty.
    pub fn take_all(&mut self) -> Vec<u16> {
        self.note_all();
        std::mem::take(&mut self.cards)
    }

    /// Swaps the library with another list (searching a graveyard as if it were one).
    pub fn swap_with(&mut self, other: &mut Vec<u16>) {
        self.note_all();
        std::mem::swap(&mut self.cards, other);
    }
}

impl Extend<u16> for Library {
    fn extend<I: IntoIterator<Item = u16>>(&mut self, it: I) {
        self.cards.extend(it);
    }
}

impl From<Vec<u16>> for Library {
    fn from(cards: Vec<u16>) -> Library {
        Library {
            cards,
            seen: Cell::default(),
        }
    }
}

impl FromIterator<u16> for Library {
    fn from_iter<I: IntoIterator<Item = u16>>(it: I) -> Library {
        Vec::from_iter(it).into()
    }
}

impl Deref for Library {
    type Target = [u16];
    fn deref(&self) -> &[u16] {
        self.note_all();
        &self.cards
    }
}

impl DerefMut for Library {
    fn deref_mut(&mut self) -> &mut [u16] {
        self.note_all();
        &mut self.cards
    }
}

impl PartialEq<Vec<u16>> for Library {
    fn eq(&self, other: &Vec<u16>) -> bool {
        self[..] == other[..]
    }
}

impl<const N: usize> PartialEq<[u16; N]> for Library {
    fn eq(&self, other: &[u16; N]) -> bool {
        self[..] == other[..]
    }
}

impl PartialEq for Library {
    fn eq(&self, other: &Library) -> bool {
        self[..] == other[..]
    }
}
