//! Proof that an engine change left play unchanged: plays fixed-seed games and prints one
//! fingerprint per run. Two builds that print the same fingerprints played the same games.
//!
//! `cargo run --release --example sim_fingerprint -- <data dir> <games> [--seed N]
//! [--threads T] [--log] [--peer] [<deck file>...]`
//!
//! Each game seats four different decks from the pool (the deck files, plus the twelve
//! peer-field decks with `--peer`) on the seed `mix(seed, g)`, as `baseline` does. The
//! fingerprint covers, for every game: the winner, the round, the next number the game's
//! random generator would give (so every random choice made), each player's life, poison,
//! commander damage and every zone card by card, and every permanent left on the battlefield
//! (owner, controller, card, counters, damage, keywords, tapped). With `--log` the games also
//! write their full play-by-play log and every line of it is hashed (slower; the strongest
//! check: every cast, trigger, attack and block must read the same).
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::state::Game;
use msh_deckbuilder::playtest::{self, Prepared};
use std::sync::atomic::{AtomicUsize, Ordering};

fn mix(seed: u64, g: u64) -> u64 {
    let mut z = seed
        .wrapping_add(g.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// FNV-1a over 64-bit words and bytes.
struct H(u64);
impl H {
    fn new() -> H {
        H(0xCBF2_9CE4_8422_2325)
    }
    fn u(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    fn i(&mut self, v: i64) {
        self.u(v as u64)
    }
    fn bytes(&mut self, s: &[u8]) {
        self.u(s.len() as u64);
        for &b in s {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    fn cards(&mut self, v: &[u16]) {
        self.u(v.len() as u64);
        for &c in v {
            self.u(c as u64);
        }
    }
}

fn fingerprint(g: &mut Game, winner: usize) -> u64 {
    let mut h = H::new();
    h.u(winner as u64);
    h.u(g.round as u64);
    h.u(g.next_id as u64);
    for p in &g.players {
        h.i(p.life as i64);
        h.u(p.poison as u64);
        h.u(p.alive as u64);
        h.cards(&p.library);
        h.cards(&p.hand);
        h.cards(&p.graveyard);
        h.cards(&p.exile);
        h.u(p.command.len() as u64);
        for &(c, s) in &p.command {
            h.u(c as u64);
            h.u(s as u64);
        }
        for row in &p.cmd_damage {
            for &d in row {
                h.i(d as i64);
            }
        }
        for &c in &p.casts {
            h.u(c as u64);
        }
    }
    h.u(g.perms.len() as u64);
    for p in &g.perms {
        h.u(p.id as u64);
        h.u(p.owner as u64);
        h.u(p.ctrl as u64);
        match p.card {
            Some((o, c)) => {
                h.u(1 + o as u64);
                h.u(c as u64);
            }
            None => h.u(0),
        }
        h.bytes(format!("{:?}", p.tok).as_bytes());
        h.u(p.types as u64);
        h.i(p.base_p as i64);
        h.i(p.base_t as i64);
        h.i(p.counters as i64);
        h.i(p.other_counters as i64);
        h.i(p.loyalty as i64);
        h.i(p.damage as i64);
        h.u(p.kw as u64);
        h.u(p.tapped as u64);
        h.u(p.commander as u64);
        match p.attached {
            Some(a) => h.u(1 + a as u64),
            None => h.u(0),
        }
    }
    if let Some(log) = &g.log {
        h.u(log.len() as u64);
        for line in log {
            h.bytes(line.as_bytes());
        }
    }
    // Last: reading it advances the generator.
    h.u(g.rng.next());
    h.0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::PathBuf::from(&args[1]);
    let games: usize = args[2].parse().expect("games");
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let (mut seed, mut threads, mut peer, mut log) = (20261205u64, 1usize, false, false);
    let mut files: Vec<String> = Vec::new();
    let mut k = 3;
    while k < args.len() {
        match args[k].as_str() {
            "--seed" => {
                seed = args[k + 1].parse().expect("seed");
                k += 2;
            }
            "--threads" => {
                threads = args[k + 1].parse().expect("threads");
                k += 2;
            }
            "--peer" => {
                peer = true;
                k += 1;
            }
            "--log" => {
                log = true;
                k += 1;
            }
            _ => {
                files.push(args[k].clone());
                k += 1;
            }
        }
    }
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let mut pool: Vec<Prepared> = files
        .iter()
        .map(|f| Prepared::new(&Deck::load(std::path::Path::new(f), &db).unwrap(), &db))
        .collect();
    if peer {
        for d in msh_deckbuilder::table::peer_decks(&db) {
            pool.push(Prepared::new(&d, &db));
        }
    }
    assert!(pool.len() >= 4, "the pool needs 4 decks");

    let next = AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::with_capacity(games));
    std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, games.max(1)) {
            scope.spawn(|| {
                let mut mine: Vec<(usize, u64, usize)> = Vec::new();
                loop {
                    let g = next.fetch_add(1, Ordering::Relaxed);
                    if g >= games {
                        break;
                    }
                    let mut rng = Rng::new(mix(seed, g as u64));
                    let mut picks: Vec<usize> = (0..pool.len()).collect();
                    rng.shuffle(&mut picks);
                    let table: Vec<&Prepared> = picks[..4].iter().map(|&i| &pool[i]).collect();
                    let mut game = Game::new(&table, &rules, Rng::new(rng.next()));
                    if log {
                        game.log = Some(Vec::new());
                    }
                    let winner = playtest::play(&mut game);
                    let lines = game.log.as_ref().map_or(0, |l| l.len());
                    mine.push((g, fingerprint(&mut game, winner), lines));
                }
                results.lock().unwrap().extend(mine);
            });
        }
    });
    let mut recs = results.into_inner().unwrap();
    recs.sort_by_key(|r| r.0);
    let mut all = H::new();
    let mut lines = 0usize;
    for (_, f, l) in &recs {
        all.u(*f);
        lines += l;
    }
    println!(
        "{} games, seed {}, pool of {} decks{}: fingerprint {:016x}{}",
        games,
        seed,
        pool.len(),
        if peer { " (with the peer field)" } else { "" },
        all.0,
        if log {
            format!(" ({} log lines hashed)", lines)
        } else {
            String::new()
        }
    );
}
