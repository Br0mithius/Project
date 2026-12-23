//! The payment planner (`Game::plan_payment_from`) against a brute-force solver, on random
//! costs and sources: it never refuses a cost that can be paid, never allows one that can't,
//! and its plans really pay.

use super::compile::COLORLESS;
use super::league_cards_tests::*;
use super::tests::*;
use super::*;

/// (Index of the permanent, colours it makes, how much, whether it is used up).
type Source = (usize, u8, u8, bool);

/// How several mana of one source may be spent.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// All one colour.
    One,
    /// Two of each colour (Ramos).
    TwoOfEach,
    /// Any combination (Baxter Building's filter).
    Any,
}

const RAMOS: usize = 0;
const BAXTER: usize = 1;

/// Every way to pay the symbols from `at` on, until `ok` takes one.
fn assign(symbols: &[u8], srcs: &[Source], kinds: &[Kind], gave: &mut Vec<[u8; 6]>, ok: &dyn Fn(&[[u8; 6]]) -> bool) -> bool {
    let Some((&symbol, rest)) = symbols.split_first() else {
        return ok(gave);
    };
    for i in 0..srcs.len() {
        for c in (0..6).filter(|c| symbol & srcs[i].1 & (1 << c) != 0) {
            let sum: u8 = gave[i].iter().sum();
            let free = match kinds[i] {
                Kind::One => sum < srcs[i].2 && sum == gave[i][c],
                Kind::TwoOfEach => gave[i][c] < 2,
                Kind::Any => sum < srcs[i].2,
            };
            if free {
                gave[i][c] += 1;
                let done = assign(rest, srcs, kinds, gave, ok);
                gave[i][c] -= 1;
                if done {
                    return true;
                }
            }
        }
    }
    false
}

/// Can `cost` be paid, with Baxter Building making {C} or used as a filter for {4}?
fn payable(cost: &Mana, srcs: &[Source], kinds: &[Kind], pool: u32) -> bool {
    let mut symbols: Vec<u8> =
        (0..5).flat_map(|c| std::iter::repeat_n(1u8 << c, cost.pips[c] as usize)).collect();
    symbols.extend(std::iter::repeat_n(COLORLESS, cost.colorless as usize));
    symbols.extend(cost.hybrid.iter().filter(|&&h| h != 0));
    let try_with = |srcs: &[Source], kinds: &[Kind], filter: Option<usize>| {
        assign(&symbols, srcs, kinds, &mut vec![[0; 6]; srcs.len()], &|gave| {
            let left = |i: usize| srcs[i].2 as u32 - gave[i].iter().map(|&n| n as u32).sum::<u32>();
            let others: u32 = (0..srcs.len()).filter(|&i| Some(i) != filter).map(left).sum();
            // The filter's own mana can't pay its {4}.
            let own = filter.map_or(0, |f| left(f).min(cost.generic as u32));
            others + pool + own >= cost.generic as u32 + if filter.is_some() { 4 } else { 0 }
        })
    };
    if try_with(srcs, kinds, None) {
        return true;
    }
    let Some(f) = srcs.iter().position(|s| s.0 == BAXTER) else {
        return false;
    };
    let (mut srcs, mut kinds) = (srcs.to_vec(), kinds.to_vec());
    srcs[f] = (BAXTER, 0b11111, 4, false);
    kinds[f] = Kind::Any;
    try_with(&srcs, &kinds, Some(f))
}

#[test]
fn plans_agree_with_a_brute_force_solver() {
    let d = deck(&["Ramos, Dragon Engine", "Baxter Building"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    assert!(g.filter_of(BAXTER).is_some());
    let mut seed: u64 = 88172645463325252;
    let mut roll = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) % n
    };
    for (ramos, baxter, big) in
        [(false, false, false), (false, false, true), (true, false, false), (false, true, false), (false, true, true), (true, true, true)]
    {
        let mut paid = 0;
        for _ in 0..30_000 {
            let (mut srcs, mut kinds): (Vec<Source>, Vec<Kind>) = Default::default();
            if ramos {
                srcs.push((RAMOS, 0b11111, 10, false));
                kinds.push(Kind::TwoOfEach);
            }
            if baxter {
                srcs.push((BAXTER, COLORLESS, 1, false));
                kinds.push(Kind::One);
            }
            for j in 0..1 + roll(6) as usize {
                let (colors, amount) = match roll(if big { 8 } else { 5 }) {
                    0 | 1 => (1 << roll(5), 1),
                    2 => (1 << roll(5) | 1 << roll(5), 1),
                    3 => (0b11111, 1),
                    4 => (COLORLESS, 1 + roll(2) as u8),
                    5 => (0b11111, 2),
                    6 => (0b11111, 3),
                    _ => (0b11111, 1 + roll(4) as u8),
                };
                srcs.push((100 + j, colors, amount, roll(4) == 0));
                kinds.push(Kind::One);
            }
            let mut cost = Mana::default();
            let colors = [roll(5), roll(5), roll(5)];
            for _ in 0..roll(6) {
                cost.pips[colors[roll(3) as usize] as usize] += 1;
            }
            cost.generic = roll(4) as u8;
            if roll(6) == 0 {
                cost.colorless = 1 + roll(2) as u8;
            }
            if roll(6) == 0 {
                cost.hybrid[0] = 1 << roll(5) | 1 << roll(5);
            }
            let pool = if roll(4) == 0 { roll(3) as u8 } else { 0 };
            g.players[0].pool = pool;
            g.ext.reserve.set(if roll(3) == 0 { roll(32) as u8 } else { 0 });
            let can = payable(&cost, &srcs, &kinds, pool as u32);
            let plan = g.plan_payment_from(0, &cost, &srcs);
            assert_eq!(plan.is_some(), can, "{cost:?} from {srcs:?}, pool {pool}: {plan:?}");
            if let Some((used, from_pool, _)) = plan {
                paid += 1;
                let keep = |i: &usize| used.contains(&srcs[*i].0);
                let s: Vec<Source> = (0..srcs.len()).filter(keep).map(|i| srcs[i]).collect();
                let k: Vec<Kind> = (0..srcs.len()).filter(keep).map(|i| kinds[i]).collect();
                assert!(payable(&cost, &s, &k, from_pool as u32), "{cost:?} from {srcs:?}: {used:?}");
            }
        }
        assert!(paid > 5_000, "{paid} payable costs");
    }
}
