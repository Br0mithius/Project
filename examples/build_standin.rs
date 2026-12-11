//! Builds a stand-in deck for a league player whose list is unknown: the commander, an
//! archetype, the colours played, a realistic pool for those colours (`table::realistic_pool`,
//! as the peer field: every common and uncommon plus sampled rares and mythics) and the cards
//! the player is known to have (trade picks), auto-built for the archetype.
//!
//! `cargo run --release --example build_standin -- <data dir> "<commander>" <colours> "<archetype>|none" <seed> <out file> [--with "<card>;<card>..."] [--keep "<card>;..."] [--keep-type <Type>:<n>] [--keep-removal <colour>:<n>] [--piper <colour>] [--own] [--spares N]`
//!
//! `--keep-type Elf:16` keeps the 16 best-scoring Elves of the pool, `--keep-removal W:7` the 7
//! best white removal cards (the player's known plan), and the builder fills the rest.
use msh_deckbuilder::card::ColorSet;
use msh_deckbuilder::db::CardDb;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let mut rules = msh_deckbuilder::league::app_rules(&dir, None);
    // Build from the pool only (a measurement data folder may not enforce the collection).
    rules.enforce_collection = true;
    let cmd = db.get(&a[1]).expect("commander").clone();
    let colors = ColorSet::parse(&a[2]).expect("colours");
    // "none": the plain auto-build (`archetypes::autobuild`), e.g. for a Piper deck.
    let arch = msh_deckbuilder::archetypes::ARCHETYPES
        .iter()
        .find(|x| x.name.eq_ignore_ascii_case(&a[3]));
    assert!(arch.is_some() || a[3] == "none", "archetype");
    let piper: Option<char> = a
        .iter()
        .position(|x| x == "--piper")
        .and_then(|i| a[i + 1].chars().next())
        .map(|c| c.to_ascii_uppercase());
    let seed: u64 = a[4].parse().expect("seed");
    // The pool is sampled in the colours played, not the commander's whole identity (Super-
    // Skrull is WUBRG; Elrond is blue and plays green through The Prismatic Piper).
    let mut pool_cmd = cmd.clone();
    pool_cmd.color_identity = a[2]
        .chars()
        .map(|c| c.to_ascii_uppercase().to_string())
        .collect();
    // `--pool <commons/uncommons per colour> <rares>`: a deeper pool for a player who has
    // added cards outside the trade market (shops, skill trees, auctions); default 66 14.
    let (pc, pr) = a
        .iter()
        .position(|x| x == "--pool")
        .map(|i| (a[i + 1].parse().expect("pool size"), a[i + 2].parse().expect("rares")))
        .unwrap_or((66, 14));
    // `--own`: the data folder's own collection (collection.txt) instead of a sampled pool,
    // e.g. to grow the owner's tested list to a new deck size with `--keep`.
    // `--spares N`: a pool the size of a real league collection, as the league's packs give
    // every player about the same depth: only the `--with` cards (the player's list and
    // picks) plus N cards drawn at pack rates (10 common : 3 uncommon : 7/8 rare : 1/8
    // mythic) from every league card, of which those in the colours played are kept (a
    // two-colour deck keeps about half).
    let spares: Option<usize> = a
        .iter()
        .position(|x| x == "--spares")
        .map(|i| a[i + 1].parse().expect("spares"));
    let base = if let Some(n) = spares {
        let colors_played = ColorSet::parse(&a[2]).expect("colours");
        let mut by: [Vec<&msh_deckbuilder::card::Card>; 4] = Default::default();
        for c in db.cards.iter().filter(|c| c.name != cmd.name && !c.is_basic()) {
            let k = match c.rarity.as_str() {
                "common" => 0,
                "uncommon" => 1,
                "rare" => 2,
                "mythic" => 3,
                _ => continue,
            };
            by[k].push(c);
        }
        let mut s = seed | 1;
        let mut next = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let weights = [80u64, 24, 7, 1];
        let mut counts = std::collections::BTreeMap::new();
        for _ in 0..n {
            let mut r = next() % 112;
            let mut k = 0;
            while r >= weights[k] {
                r -= weights[k];
                k += 1;
            }
            if by[k].is_empty() {
                continue;
            }
            let c = by[k][(next() % by[k].len() as u64) as usize];
            if c.identity().is_subset_of(colors_played) {
                counts.insert(c.name.clone(), 1);
            }
        }
        counts.insert(cmd.name.clone(), 1);
        msh_deckbuilder::db::Collection::new(std::path::PathBuf::new(), counts)
    } else if a.iter().any(|x| x == "--own") {
        msh_deckbuilder::db::Collection::load(&dir.join("collection.txt")).expect("collection.txt")
    } else {
        msh_deckbuilder::table::realistic_pool(&pool_cmd, &db, pc, pr, seed)
    };
    let mut counts = base.counts.clone();
    if let Some(i) = a.iter().position(|x| x == "--with") {
        for name in a[i + 1].split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let c = db
                .get(name)
                .unwrap_or_else(|| panic!("{} not in the card list", name));
            let n = counts.entry(c.name.clone()).or_insert(0);
            *n = (*n).max(1);
        }
    }
    // Only the colours played (the commander's identity may be wider: Super-Skrull is
    // WUBRG); lands too, by identity (colourless ones stay). Built through
    // `Collection::new` so its lookup index agrees.
    counts.retain(|name, _| {
        db.get(name)
            .is_some_and(|c| c.identity().is_subset_of(colors))
    });
    let pool = msh_deckbuilder::db::Collection::new(base.path.clone(), counts);
    let build = |rules: &msh_deckbuilder::db::Rules| match arch {
        Some(arch) if piper.is_none() => {
            msh_deckbuilder::archetypes::autobuild_as(arch, &cmd, &db, &pool, rules)
        }
        _ => {
            let (d, short, _) = msh_deckbuilder::archetypes::autobuild(
                &cmd,
                &db,
                &pool,
                rules,
                Some(colors),
                piper,
            );
            (d, short)
        }
    };
    let (mut deck, mut short) = build(&rules);
    // The player's known plan: keep the best cards of a type / of a colour's removal.
    let arg = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].clone());
    let mut keep: Vec<String> = Vec::new();
    let ranked = |want: &dyn Fn(&msh_deckbuilder::card::Card) -> bool,
                  n: usize,
                  deck: &msh_deckbuilder::deck::Deck|
     -> Vec<String> {
        let mut c: Vec<(f32, String)> = db
            .cards
            .iter()
            .filter(|c| !c.is_land() && pool.owned(&c.name) > 0 && want(c))
            .map(|c| {
                (
                    msh_deckbuilder::analysis::score_card(c, deck, &db, &rules).0,
                    c.name.clone(),
                )
            })
            .collect();
        c.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
        c.into_iter().take(n).map(|x| x.1).collect()
    };
    // Named cards the player is known to play.
    if let Some(v) = arg("--keep") {
        keep.extend(
            v.split(';')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty()),
        );
    }
    if let Some(v) = arg("--keep-type") {
        let (ty, n) = v.split_once(':').expect("Type:n");
        let n: usize = n.parse().expect("n");
        keep.extend(ranked(&|c| c.type_line.contains(ty), n, &deck));
    }
    if let Some(v) = arg("--keep-removal") {
        let (col, n) = v.split_once(':').expect("colour:n");
        let n: usize = n.parse().expect("n");
        let col = ColorSet::parse(col).expect("colour");
        keep.extend(ranked(
            &|c| c.identity() == col && c.roles().contains(&msh_deckbuilder::card::Role::Removal),
            n,
            &deck,
        ));
    }
    if !keep.is_empty() {
        eprintln!("kept: {}", keep.join("; "));
        rules.keep = keep;
        let built = build(&rules);
        deck = built.0;
        short = built.1;
    }
    let text = deck.to_text();
    std::fs::write(&a[5], &text).expect("write");
    eprintln!(
        "{} ({}), {} archetype, seed {}: {} cards, pool short by {}",
        cmd.name,
        colors,
        arch.map(|x| x.name).unwrap_or("no"),
        seed,
        deck.total_count(&rules),
        short
    );
}
