//! The learned pilot (`learned`, `ai::exp::LEARNED`): its network file, its arithmetic, and
//! that it plays by default.
use super::ai::exp;
use super::learned::{CAND, Net, STATE, net};
use super::state::Game;
use super::{Prepared, play};
use crate::analysis::Rng;
use crate::db::CardDb;

fn bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A network small enough to work out by hand: one unit of the first hidden layer adds up the
/// board's first number, twice the candidate's and three times the bot's own candidate's, less
/// 1; the second doubles that, the output takes five times the second, plus a half.
#[test]
fn the_network_adds_up_as_trained() {
    let (inputs, h1, h2) = (STATE + 2 * CAND, 32, 16);
    let mut file = vec![4.0, inputs as f32, h1 as f32, h2 as f32, 1.0];
    let mut first = vec![0.0; inputs * h1];
    first[0] = 1.0;
    first[STATE * h1] = 2.0;
    first[(STATE + CAND) * h1] = 3.0;
    file.extend(&first);
    file.push(-1.0);
    file.extend(vec![0.0; h1 - 1]);
    let mut second = vec![0.0; h1 * h2];
    second[0] = 2.0;
    file.extend(&second);
    file.extend(vec![0.0; h2]);
    file.push(5.0);
    file.extend(vec![0.0; h2 - 1]);
    file.push(0.5);
    let net = Net::read(&bytes(&file));
    let (mut s, mut own, mut c) = ([0.0; STATE], [0.0; CAND], [0.0; CAND]);
    (s[0], own[0], c[0]) = (0.5, 0.25, 1.0);
    let start = net.start(&s, &own);
    assert_eq!(net.score(&start, &c), 10.0 * (0.5 + 2.0 + 0.75 - 1.0) + 0.5);
    // Below 0 a hidden unit is off.
    c[0] = -3.0;
    assert_eq!(net.score(&start, &c), 0.5);
    // Inputs are cut off at 4, as in training.
    c[0] = 100.0;
    assert_eq!(net.score(&start, &c), 10.0 * (0.5 + 8.0 + 0.75 - 1.0) + 0.5);
}

/// The app's network reads whole, and every number in it is a sensible one.
#[test]
fn the_shipped_network_reads() {
    let n = net();
    let s = n.score(&n.start(&[0.5; STATE], &[0.5; CAND]), &[0.5; CAND]);
    assert!(s.is_finite());
}

/// It plays by default, the bit turns it off, and a game is the same every time.
#[test]
fn it_plays_by_default_and_the_bit_turns_it_off() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let decks = crate::table::peer_decks(&db);
    let run = |flags: exp::Bits| {
        let ds: Vec<Prepared> = decks[..4]
            .iter()
            .map(|d| {
                let mut p = Prepared::new(d, &db);
                p.ai_flags = flags;
                p
            })
            .collect();
        let refs: Vec<&Prepared> = ds.iter().collect();
        let mut g = Game::new(&refs, &crate::db::Rules::default(), Rng::new(5));
        g.log = Some(Vec::new());
        play(&mut g);
        g.log.take().unwrap()
    };
    let learned = |log: &[String]| log.iter().filter(|l| l.contains(" has learned: ")).count();
    let on = run(0);
    assert!(learned(&on) > 5, "{} choices", learned(&on));
    assert_eq!(on, run(0));
    assert_eq!(learned(&run(exp::LEARNED)), 0);
}
