//! Games where the order of our shuffled library is chosen by the caller, for measuring
//! which cards win more together (research/SYNERGY_ROADMAP.md).
//!
//! A shuffle is a fair experiment: where each card lands doesn't depend on anything else in
//! the game. So "games where A and B were near the top" can be compared with "games where only
//! A was" without the usual trap that longer games draw more cards. Knowing the order lets
//! one run measure every pair of cards in the deck at once; choosing it deals a rare pair as
//! often as we like.

use super::opening::Opening;
use super::{Game, Prepared, lab, play};
use crate::analysis::Rng;
use crate::db::Rules;

/// How a game went for our seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dealt {
    pub won: bool,
    /// Cards gone from the library when the game ended (drawn, milled or searched out).
    pub depth: u8,
}

/// Game number `n`'s library order: slots of the deck list, the top card first. Its own random
/// stream, so it says nothing about the rest of the game.
pub fn order(slots: usize, seed: u64, n: u64) -> Vec<u8> {
    let mut v: Vec<u8> = (0..slots as u8).collect();
    Rng::new(lab::mix(seed.rotate_left(17) ^ lab::mix(n ^ 0xDEA1))).shuffle(&mut v);
    v
}

/// Plays game number `n` of `seed` with `deck` in our seat and its library in `order` (slots,
/// the top card first). Seats, opponents and the rest of the shuffles are the same for every
/// deck and every order.
pub fn game(
    deck: &Prepared,
    table: &[Prepared],
    rules: &Rules,
    seed: u64,
    n: u64,
    order: &[u8],
) -> Dealt {
    let seats = rules.players.clamp(2, 4) as usize;
    let mut rng = Rng::new(lab::mix(seed ^ lab::mix(n)));
    let mut picks: Vec<usize> = (0..table.len()).collect();
    rng.shuffle(&mut picks);
    let seat = n as usize % seats;
    let mut decks: Vec<&Prepared> = (1..seats)
        .map(|i| &table[picks[(i - 1) % picks.len()]])
        .collect();
    decks.insert(seat, deck);
    let cards = order
        .iter()
        .rev()
        .map(|&s| deck.library_card(s as usize))
        .collect();
    let start = Opening::Order(cards);
    let mut g = Game::new_opening(&decks, rules, Rng::new(rng.next()), seat, &start);
    if rules.focus_us > 1.0 {
        g.ext.hated = Some((seat, rules.focus_us));
    }
    let won = play(&mut g) == seat;
    Dealt {
        won,
        depth: (order.len().saturating_sub(g.players[seat].library.len())) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::CardDb;
    use crate::deck::Deck;

    fn deck() -> Prepared {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let db = CardDb::load(&dir.join("data/cards.json")).unwrap();
        let f = dir.join("league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt");
        Prepared::new(&Deck::load(&f, &db).unwrap(), &db)
    }

    /// The order given is the order drawn: the opening hand comes off its top.
    #[test]
    fn the_opening_hand_comes_from_the_top_of_the_order() {
        let d = deck();
        let slot = |name: &str| {
            let c = d.card_index(name).unwrap();
            (0..d.library_len()).find(|&s| d.library_card(s) == c).unwrap() as u8
        };
        // Four lands, a rock and two cheap plays: always kept.
        let mut top: Vec<u8> = [
            "Command Tower",
            "Scoured Barrens",
            "Wind-Scarred Crag",
            "Avengers Tower",
            "Arcane Signet",
            "Vampire Nighthawk",
            "Stony-Voiced Goblins",
        ]
        .map(slot)
        .to_vec();
        let rest: Vec<u8> = order(d.library_len(), 5, 0)
            .into_iter()
            .filter(|s| !top.contains(s))
            .collect();
        top.extend(rest);
        let cards: Vec<u16> = top.iter().rev().map(|&s| d.library_card(s as usize)).collect();
        for seat in 0..2 {
            let g = Game::new_opening(
                &[&d, &d],
                &Rules::default(),
                Rng::new(9),
                seat,
                &Opening::Order(cards.clone()),
            );
            // (Ten cards seen and up to ten put back, under the league's own opening rule.)
            let hand = &g.players[seat].hand;
            assert!(hand.iter().all(|c| cards[cards.len() - 17..].contains(c)));
            assert!(hand.contains(&cards[cards.len() - 5]), "the mana rock is kept");
            assert_eq!(hand.len() + g.players[seat].library.len(), d.library_len());
        }
    }

    /// A game given the very order its shuffle came out in is the same game, hand, library and
    /// winner: our seat draws its opening hand by the table's rule, whichever that is.
    #[test]
    fn a_dealt_seat_opens_by_the_same_rule_as_the_table() {
        let d = deck();
        for seed in 0..20 {
            // The first seat's shuffle is the first thing the game's random stream is used for.
            let mut lib: Vec<u16> = (0..d.library_len()).map(|s| d.library_card(s)).collect();
            Rng::new(seed).shuffle(&mut lib);
            let (table, r) = ([&d, &d, &d, &d], Rules::default());
            let mut a = Game::new(&table, &r, Rng::new(seed));
            let mut b = Game::new_opening(&table, &r, Rng::new(seed), 0, &Opening::Order(lib));
            for p in 0..4 {
                assert_eq!(a.players[p].hand, b.players[p].hand, "seed {seed}, seat {p}");
                assert_eq!(a.players[p].library, b.players[p].library);
            }
            if seed < 3 {
                assert_eq!(play(&mut a), play(&mut b));
            }
        }
    }

    /// Orders are shuffles (every slot once), differ from game to game, and replay.
    #[test]
    fn orders_are_shuffles_and_games_replay() {
        let d = deck();
        let (a, b) = (order(d.library_len(), 3, 1), order(d.library_len(), 3, 2));
        assert_ne!(a, b);
        assert_eq!(a, order(d.library_len(), 3, 1));
        let mut s = a.clone();
        s.sort_unstable();
        assert!(s.iter().enumerate().all(|(i, &x)| i == x as usize));
        let table = [deck(), deck(), deck()];
        let r = Rules::default();
        for n in 0..3 {
            let play = || game(&d, &table, &r, 3, n, &a);
            assert_eq!(play(), play());
        }
    }
}
