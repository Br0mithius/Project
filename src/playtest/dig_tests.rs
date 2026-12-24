//! The league's opening draw (`dig`): ten cards, at least three to the bottom, back up to seven.

use super::human::*;
use super::*;
use crate::db::{CardDb, LEAGUE_DIG, OpeningRule};
use crate::deck::Deck;
use std::cell::RefCell;
use std::rc::Rc;

fn thanos() -> Prepared {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let text = include_str!("../../league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt");
    Prepared::new(&Deck::from_text("t", text, &db), &db)
}

fn sorted(mut v: Vec<u16>) -> Vec<u16> {
    v.sort();
    v
}

/// Seat 0's choice for a hand of these cards (by name), the rest of the deck behind it.
fn bot(d: &Prepared, names: [&str; 10]) -> Vec<String> {
    let mut g = Game::new(&[d, d], &Rules::default(), Rng::new(1));
    let first = d.hand_indices(&names.map(String::from)).unwrap();
    let mut lib = d.library.clone();
    for c in &first {
        lib.swap_remove(lib.iter().position(|x| x == c).unwrap());
    }
    g.players[0].hand = first;
    g.players[0].library = lib.into();
    let down = dig::choose(&g, 0, &LEAGUE_DIG);
    down.iter().map(|&i| names[i].to_string()).collect()
}

/// Every seat ends with seven cards after one draw of ten, the cards put down lie at the
/// bottom, and none is lost.
#[test]
fn everyone_draws_ten_and_goes_down_to_seven() {
    let d = thanos();
    let mut more = 0;
    for seed in 0..40 {
        let g = Game::new(&[&d, &d, &d, &d], &Rules::default(), Rng::new(seed));
        for pl in &g.players {
            assert_eq!((pl.hand.len(), pl.mulligans), (7, 0));
            let all: Vec<u16> = pl.hand.iter().chain(pl.library.iter()).copied().collect();
            assert_eq!(sorted(all), sorted(d.library.clone()));
        }
    }
    // The bots sometimes put down more than the three they must.
    for seed in 0..40 {
        let mut g = Game::new(&[&d, &d], &Rules::default(), Rng::new(seed));
        let mut lib = d.library.clone();
        g.rng.shuffle(&mut lib);
        g.players[0].hand.clear();
        g.players[0].library = lib.clone().into();
        dig::deal(&mut g, 0, &LEAGUE_DIG);
        let first: Vec<u16> = lib[lib.len() - 10..].to_vec();
        let pl = &g.players[0];
        let down = pl.library.iter().take_while(|c| first.contains(c)).count();
        assert!(down >= 3 && pl.library[..3].iter().all(|c| first.contains(c)));
        more += (down > 3) as u32;
    }
    assert!(more > 5, "{more} of 40");
}

/// What the bot puts down in clear cases: spare lands from a flood, spells when lands are
/// short, never the only mana rock.
#[test]
fn the_bot_keeps_lands_and_a_rock() {
    let d = thanos();
    let land = |c: &&crate::playtest::compile::SimCard| c.is(compile::T_LAND);
    let lands: Vec<&str> = d.library.iter().map(|&c| &d.cards[c as usize]).filter(land).map(|c| c.name.as_str()).collect();
    let rock = d.cards.iter().find(|c| ai::is_rock(c) && c.is(compile::T_ARTIFACT)).unwrap().name.as_str();
    let spells: Vec<&str> = d
        .library
        .iter()
        .map(|&c| &d.cards[c as usize])
        .filter(|c| !land(c) && !ai::is_rock(c))
        .map(|c| c.name.as_str())
        .collect();
    let count = |v: &[String]| v.iter().filter(|n| lands.contains(&n.as_str())).count();
    // Eight lands, the rock and a spell.
    let l = &lands;
    let down = bot(&d, [l[0], l[5], l[10], l[15], l[20], l[25], l[28], l[30], rock, spells[0]]);
    assert!(count(&down) >= 3 && !down.iter().any(|n| n == rock), "{down:?}");
    // One land and the rock: both stay, and most of the spells go to find more lands.
    let s = &spells;
    let down = bot(&d, [l[0], rock, s[0], s[3], s[6], s[9], s[12], s[15], s[18], s[21]]);
    assert!(count(&down) == 0 && !down.iter().any(|n| n == rock) && down.len() >= 5, "{down:?}");
}

/// The human chooses what goes down: the cards named leave, as many come back, and the
/// question allows from three cards to all ten.
#[test]
fn the_player_chooses_what_goes_down() {
    let d = thanos();
    for pick in [vec![1usize, 4, 7], vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9]] {
        let seen: Rc<RefCell<Vec<Ask>>> = Rc::default();
        let (s, p) = (seen.clone(), pick.clone());
        let io = FnIo::new(move |a, _| {
            s.borrow_mut().push(a.clone());
            Answer::Pick(p.clone())
        });
        let link = HumanLink::new(0, PlayOptions::default(), Box::new(io));
        let g = Game::new_human(&[&d, &d], &Rules::default(), Rng::new(3), link);
        let asks = seen.borrow();
        assert_eq!(asks.len(), 1, "one question, once");
        let Ask::Pick { options, min, max, suggested, .. } = &asks[0] else { panic!("{:?}", asks[0]) };
        assert_eq!((options.len(), *min, *max), (10, 3, 10));
        assert!(suggested.len() >= 3);
        let pl = &g.players[0];
        let name = |c: &u16| pl.cards[*c as usize].name.clone();
        assert_eq!(pl.hand.len(), 7);
        let kept: Vec<String> = (0..10).filter(|i| !pick.contains(i)).map(|i| options[i].clone()).collect();
        assert_eq!(pl.hand[..kept.len()].iter().map(name).collect::<Vec<_>>(), kept);
        let mut down: Vec<String> = pick.iter().map(|&i| options[i].clone()).collect();
        let mut bottom: Vec<String> = pl.library[..pick.len()].iter().map(name).collect();
        down.sort();
        bottom.sort();
        assert_eq!(bottom, down);
    }
}

/// With the standard rule chosen, nobody draws ten.
#[test]
fn london_is_still_there() {
    let d = thanos();
    let london = Rules { opening: OpeningRule::London, ..Rules::default() };
    let went = (0..60)
        .map(|s| Game::new(&[&d, &d], &london, Rng::new(s)))
        .filter(|g| {
            let pl = &g.players[0];
            assert_eq!(pl.hand.len(), 7 - opening::to_bottom(pl.mulligans));
            pl.mulligans > 0
        })
        .count();
    assert!(went > 0, "some first hands go back");
}
