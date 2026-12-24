//! Which commander wins most from one pool: builds, screens and tunes decks for many
//! commanders the same way, against weighted table mixes (`pod_compare --mix` files).
//!
//! `commander_lab build <data dir> <out dir> <names file>`: every build of each commander in
//! the file (one per line, `name|anything`): the auto-build, one per archetype it fits, and
//! for a one-colour commander one per Prismatic Piper colour. A commander the pool lacks is
//! added to it for its own builds only.
//! `commander_lab play <data dir> <games> <seed> <focus> <mix>,<mix>... <deck>...`: each
//! deck's win rate on each mix, all on the same games, and their mean.
//! `commander_lab tune <data dir> <deck> <out deck> <seed> <focus> <mix>,<mix>... [variants
//! games rounds confirm]`: `interact`'s design-model-search-confirm rounds on those mixes (equal
//! weight each), then one land more or fewer, never above `MAX_LANDS`.
use msh_deckbuilder::archetypes;
use msh_deckbuilder::card::{COLORS, ColorSet};
use msh_deckbuilder::db::{CardDb, Collection, Rules};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::interact::{self, Model, Obs};
use msh_deckbuilder::playtest::compile::compile;
use msh_deckbuilder::playtest::{Prepared, lab::play_all};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize};

/// The most lands `tune` allows: what the Dec 17 Thanos list plays. The simulator hides mana flood,
/// so without a limit tuning keeps adding lands past the league's cap (research/other_commanders.md).
const MAX_LANDS: u32 = 33;

fn too_many_lands(deck: &Deck, db: &CardDb) -> bool {
    let is_land = |n: &str| db.get(n).is_some_and(|c| c.is_land());
    let lands = deck.cards.iter().filter(|(n, _)| is_land(n));
    lands.map(|(_, &k)| k).sum::<u32>() > MAX_LANDS
}

/// One table of a mix: its share of the mix, and its decks.
type Tables = Vec<(f64, Vec<Prepared>)>;

fn load_mix(file: &str, db: &CardDb) -> Tables {
    let mut t: Tables = std::fs::read_to_string(file)
        .expect("mix file")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut p = l.split('\t');
            let w: f64 = p.next().unwrap().trim().parse().expect("weight");
            let decks = p
                .map(|f| Prepared::new(&Deck::load(Path::new(f.trim()), db).expect(f), db))
                .collect();
            (w, decks)
        })
        .collect();
    let sum: f64 = t.iter().map(|x| x.0).sum();
    t.iter_mut().for_each(|x| x.0 /= sum);
    t
}

/// `deck` in `base`'s library slots when it differs only by swaps, else on its own.
fn prepare(base: &Deck, prep: &Prepared, deck: &Deck, db: &CardDb) -> Prepared {
    let paired = || {
        if base.commanders() != deck.commanders() {
            return None;
        }
        let (mut out, mut add) = (Vec::new(), Vec::new());
        let names: std::collections::BTreeSet<&String> =
            base.cards.keys().chain(deck.cards.keys()).collect();
        for n in names {
            let d = deck.count_of(n) as i64 - base.count_of(n) as i64;
            let list = if d < 0 { &mut out } else { &mut add };
            list.extend(std::iter::repeat_n(n, d.unsigned_abs() as usize));
        }
        if out.len() != add.len() {
            return None;
        }
        let swaps = out
            .iter()
            .zip(&add)
            .map(|(o, a)| Some((prep.card_index(&db.get(o)?.name)?, compile(db.get(a)?))))
            .collect::<Option<Vec<_>>>()?;
        Some(prep.with_swaps(&swaps))
    };
    paired().unwrap_or_else(|| Prepared::new(deck, db))
}

/// Per deck and mix: win rate, paired gain over the first deck and its squared error (points).
fn play(
    decks: &[Deck],
    mixes: &[Tables],
    db: &CardDb,
    rules: &Rules,
    games: u32,
    seed: u64,
) -> Vec<Vec<[f64; 3]>> {
    let base = Prepared::new(&decks[0], db);
    let preps: Vec<Prepared> = decks
        .iter()
        .map(|d| prepare(&decks[0], &base, d, db))
        .collect();
    let refs: Vec<&Prepared> = preps.iter().collect();
    let mut res = vec![vec![[0.0; 3]; mixes.len()]; decks.len()];
    for (m, mix) in mixes.iter().enumerate() {
        for (t, (w, opps)) in mix.iter().enumerate() {
            let g = ((games as f64 * w).round() as u32).max(1);
            let s = seed.wrapping_add((m as u64 * 100 + t as u64) * 1_000_003);
            let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
            let o = play_all(&refs, opps, rules, g, s, &done, &cancel);
            for (i, r) in res.iter_mut().enumerate() {
                let d = o.diff(i, 0);
                r[m][0] += 100.0 * w * o.win_rate(i) as f64;
                r[m][1] += 100.0 * w * d.gain as f64;
                r[m][2] += (100.0 * w * d.stderr as f64).powi(2);
            }
        }
    }
    res
}

/// Mean gain over the mixes and its standard error.
fn gain(r: &[[f64; 3]]) -> (f64, f64) {
    let n = r.len() as f64;
    (
        r.iter().map(|x| x[1]).sum::<f64>() / n,
        r.iter().map(|x| x[2]).sum::<f64>().sqrt() / n,
    )
}

fn build(dir: &Path, out: &Path, names: &str, db: &CardDb, rules: &Rules, pool: &Collection) {
    std::fs::create_dir_all(out).expect("out dir");
    let mut index = String::new();
    for (k, line) in std::fs::read_to_string(names)
        .expect("names")
        .lines()
        .enumerate()
    {
        let name = line.split('|').next().unwrap().trim();
        let Some(cmd) = db.get(name) else {
            println!("{}: NOT IN THE CARD LIST", name);
            continue;
        };
        let mut counts = pool.counts.clone();
        counts.entry(cmd.name.clone()).or_insert(1);
        let coll = Collection::new(dir.join("collection.txt"), counts);
        let mut builds = vec![(
            "auto".to_string(),
            archetypes::autobuild(cmd, db, &coll, rules, None, None).0,
        )];
        if cmd.identity().count() > 2 {
            let (d, _, _) =
                archetypes::autobuild(cmd, db, &coll, rules, Some(cmd.identity()), None);
            builds.push(("all colours".into(), d));
        }
        for a in archetypes::ARCHETYPES {
            if archetypes::commander_fits(a, cmd) {
                builds.push((
                    a.name.into(),
                    archetypes::autobuild_as(a, cmd, db, &coll, rules).0,
                ));
            }
        }
        if cmd.identity().count() <= 1 {
            for c in (0..5)
                .filter(|&i| !cmd.identity().contains(i))
                .map(|i| COLORS[i])
            {
                let both = cmd.identity().union(ColorSet::from_char(c));
                let (d, _, _) = archetypes::autobuild(cmd, db, &coll, rules, Some(both), Some(c));
                builds.push((format!("Piper {}", c), d));
            }
        }
        let mut seen = Vec::new();
        for (b, (what, d)) in builds.into_iter().enumerate() {
            let bad = d
                .validate(db, &coll, rules)
                .into_iter()
                .any(|p| matches!(p.severity, msh_deckbuilder::deck::Severity::Error));
            if bad || d.total_count(rules) != rules.deck_size {
                println!("{} / {}: not legal, skipped", cmd.name, what);
                continue;
            }
            let text = d.to_text();
            if seen.contains(&text) {
                continue;
            }
            let file = out.join(format!("c{:03}_{:02}.txt", k, b));
            std::fs::write(&file, &text).expect("write");
            seen.push(text);
            index += &format!("{}\t{}\t{}\n", file.display(), cmd.name, what);
        }
    }
    std::fs::write(out.join("index.tsv"), index).expect("index");
}

/// `interact`'s design with every owned legal spell left out on the bench: its own bench drops
/// what the builder calls filler, which leaves a two-colour deck from a small pool nothing to try.
fn design(deck: &Deck, db: &CardDb, coll: &Collection, rules: &Rules) -> interact::Design {
    let mut d = interact::design_for(deck, db, coll, rules, usize::MAX);
    let id = deck.identity(db).unwrap_or(ColorSet(0b11111));
    let extra: Vec<String> = coll
        .counts
        .keys()
        .filter_map(|n| db.get(n))
        .filter(|c| {
            !c.is_land()
                && c.identity().is_subset_of(id)
                && coll.owned(&c.name) > deck.used(&c.name)
                && (!rules.singleton || deck.used(&c.name) == 0)
                && !d.cards.contains(&c.name)
        })
        .map(|c| c.name.clone())
        .collect();
    let n = extra.len();
    d.cards.splice(d.basics..d.basics, extra);
    d.basics += n;
    d
}

#[allow(clippy::too_many_arguments)]
fn tune(
    deck: Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    mixes: &[Tables],
    seed: u64,
    [variants, games, rounds, confirm]: [usize; 4],
) -> Deck {
    let mut cur = deck;
    let confirm = confirm as u32;
    let mut last: Option<(interact::Design, Vec<f64>)> = None;
    for r in 0..rounds {
        let s = seed.wrapping_mul(1000) + r as u64 * 100;
        let design = design(&cur, db, coll, rules);
        let picks = interact::variants(&design, &cur, db, variants, 6, s);
        println!(
            "round {}: {} variants, {} spells in, {} owned spells out",
            r + 1,
            picks.len(),
            design.n_in,
            design.basics - design.n_in
        );
        let mut obs = Vec::new();
        for (b, chunk) in picks.chunks(interact::BLOCK).enumerate() {
            let mut decks = vec![cur.clone()];
            decks.extend(chunk.iter().map(|(o, a)| design.apply(&cur, o, a)));
            let res = play(&decks, mixes, db, rules, games as u32, s + 1 + b as u64);
            obs.extend(chunk.iter().zip(&res[1..]).map(|((o, a), r)| {
                let (g, se) = gain(r);
                Obs {
                    out: o.clone(),
                    add: a.clone(),
                    gain: g as f32,
                    se: se as f32,
                }
            }));
        }
        let model = Model::fit(&design, &obs, 5);
        let (out, add, predicted) = interact::search(
            &model,
            &design,
            &cur,
            db,
            8,
            interact::Plan::default().kappa,
        );
        last = Some((design.clone(), model.singles(&design)));
        let names = |v: &[usize]| {
            let n: Vec<&str> = v.iter().map(|&i| design.cards[i].as_str()).collect();
            n.join(", ")
        };
        if out.is_empty() {
            println!("round {}: nothing proposed", r + 1);
            break;
        }
        let prop = design.apply(&cur, &out, &add);
        let res = play(
            &[cur.clone(), prop.clone()],
            mixes,
            db,
            rules,
            confirm,
            s + 90,
        );
        let (g, se) = gain(&res[1]);
        let keep = g >= 2.0 * se && !too_many_lands(&prop, db);
        println!(
            "round {}: predicted {:+.2}, fresh games {:+.2} ± {:.2} {}: out {} | in {}",
            r + 1,
            predicted,
            g,
            se,
            if keep { "KEPT" } else { "not kept" },
            names(&out),
            names(&add)
        );
        if keep {
            cur = prop;
        }
    }
    // One land more (for a weak spell) or fewer (for the best spell out), up to four times.
    // Without a model (no spells to swap in) every spell is tried.
    let worth: std::collections::BTreeMap<String, f64> = last
        .map(|(d, w)| d.cards[..d.basics].iter().cloned().zip(w).collect())
        .unwrap_or_default();
    for step in 0..4u64 {
        let spells = |deck: &Deck| -> Vec<String> {
            let mut v: Vec<String> = deck
                .cards
                .keys()
                .filter(|n| db.get(n).is_some_and(|c| !c.is_land()))
                .cloned()
                .collect();
            let w = |n: &String| worth.get(n).copied().unwrap_or(0.0);
            v.sort_by(|a, b| w(a).total_cmp(&w(b)));
            v
        };
        let mut weak = spells(&cur);
        if !worth.is_empty() {
            weak.truncate(6);
        }
        let mut best: Vec<(f64, &String)> = worth
            .iter()
            .filter(|(n, _)| cur.count_of(n) == 0)
            .map(|(n, w)| (*w, n))
            .collect();
        best.sort_by(|a, b| b.0.total_cmp(&a.0));
        best.truncate(3);
        let basics: Vec<String> = cur
            .cards
            .keys()
            .filter(|n| db.get(n).is_some_and(|c| c.is_basic()))
            .cloned()
            .collect();
        let mut decks = vec![cur.clone()];
        let mut what = vec![String::new()];
        for b in &basics {
            let more = weak.iter().map(|w| (w, b));
            for (o, a) in more.chain(best.iter().map(|x| (b, x.1))) {
                let mut d = cur.clone();
                d.remove(o, 1);
                d.add(a, 1);
                let bad = d
                    .validate(db, coll, rules)
                    .into_iter()
                    .any(|p| matches!(p.severity, msh_deckbuilder::deck::Severity::Error));
                if !bad && !too_many_lands(&d, db) {
                    decks.push(d);
                    what.push(format!("{} -> {}", o, a));
                }
            }
        }
        let s = seed.wrapping_mul(1000) + 900 + 2 * step;
        let res = play(&decks, mixes, db, rules, confirm / 4, s);
        let pick = (1..decks.len()).max_by(|&a, &b| gain(&res[a]).0.total_cmp(&gain(&res[b]).0));
        let Some(i) = pick else { break };
        let two = [cur.clone(), decks[i].clone()];
        let (g, se) = gain(&play(&two, mixes, db, rules, confirm, s + 1)[1]);
        let keep = g >= 2.0 * se;
        println!(
            "lands: {} fresh games {:+.2} ± {:.2} {}",
            what[i],
            g,
            se,
            if keep { "KEPT" } else { "not kept" }
        );
        if !keep {
            break;
        }
        cur = decks[i].clone();
    }
    cur
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&a[1]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(dir);
    let mut rules = msh_deckbuilder::league::app_rules(dir, None);
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let load = |f: &str| Deck::load(Path::new(f), &db).expect(f);
    let mixes = |s: &str| -> Vec<Tables> { s.split(',').map(|f| load_mix(f, &db)).collect() };
    match a[0].as_str() {
        "build" => build(dir, Path::new(&a[2]), &a[3], &db, &rules, &coll),
        "play" => {
            let games = a[2].parse().expect("games");
            rules.focus_us = a[4].parse().expect("focus");
            let decks: Vec<Deck> = a[6..].iter().map(|f| load(f)).collect();
            for (f, d) in a[6..].iter().zip(&decks) {
                assert_eq!(d.total_count(&rules), rules.deck_size, "{}", f);
            }
            let seed = a[3].parse().expect("seed");
            for (f, r) in a[6..]
                .iter()
                .zip(play(&decks, &mixes(&a[5]), &db, &rules, games, seed))
            {
                let mean = r.iter().map(|x| x[0]).sum::<f64>() / r.len() as f64;
                let each: Vec<String> = r.iter().map(|x| format!("{:.2}", x[0])).collect();
                println!("{}\t{:.2}\t{}", f, mean, each.join("\t"));
            }
        }
        "tune" => {
            rules.focus_us = a[5].parse().expect("focus");
            let mut n = [480, 240, 2, 6000];
            for (x, v) in n.iter_mut().zip(a.iter().skip(7)) {
                *x = v.parse().expect("number");
            }
            let deck = load(&a[2]);
            let mut coll = coll;
            for c in deck.commanders() {
                let mut counts = coll.counts.clone();
                counts.entry(c.clone()).or_insert(1);
                coll = Collection::new(dir.join("collection.txt"), counts);
            }
            let seed = a[4].parse().expect("seed");
            let best = tune(deck, &db, &coll, &rules, &mixes(&a[6]), seed, n);
            std::fs::write(&a[3], best.to_text()).expect("write");
        }
        x => panic!("unknown command {}", x),
    }
}
