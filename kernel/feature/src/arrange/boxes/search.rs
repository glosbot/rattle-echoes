// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which order and which rule give the best layout: several plain ones, then small changes of the best one, a fixed
//! number of times with a fixed seed, so the same input gives the same answer.

use super::pack::{Layout, Order, Problem, RULES};

/// Places looked at, more or less, before the changes of the order stop: what takes about a second.
const BUDGET: u64 = 40_000_000;
/// The most changes of the order.
const ROUNDS: u32 = 3000;
/// Placements of one order times the pieces, at most: what bounds the time when there are many pieces.
const MOST_PLACED: usize = 20_000;
/// Up to this many pieces every order is tried.
const EVERY: usize = 6;

/// What is better: more volume placed, then fewer and earlier containers, then a smaller extent along open axes, then
/// less in the last container.
type Score = [f64; 4];

fn score(problem: &Problem, layout: &Layout) -> Score {
    let volume = |puts: &[super::pack::Put]| puts.iter().map(|p| p.size[0] * p.size[1] * p.size[2]).sum::<f64>();
    let placed: f64 = layout.bins.iter().map(|(_, puts)| volume(puts)).sum();
    let last = layout.bins.last().map_or(0, |(bin, _)| bin + 1);
    let mut extent = 0.0;
    for (bin, puts) in &layout.bins {
        if let Some(axis) = problem.bins[*bin].open {
            extent += puts.iter().fold(0.0, |m: f64, p| m.max(p.at[axis] + p.size[axis]));
        }
    }
    let rest = layout.bins.last().map_or(0.0, |(_, puts)| volume(puts));
    [-placed, last as f64, extent, rest]
}

fn better(a: &Score, b: &Score) -> bool {
    for (x, y) in a.iter().zip(b) {
        if (x - y).abs() > 1e-9 * x.abs().max(1.0) {
            return x < y;
        }
    }
    false
}

/// A small fixed generator (xorshift), so that the changes are the same every time.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

pub fn best(problem: &Problem) -> Layout {
    let pieces: Vec<(usize, u32)> =
        problem.items.iter().enumerate().flat_map(|(i, item)| (0..item.count).map(move |c| (i, c))).collect();
    let mut work = 0;
    let mut found: Option<(Score, Order, Layout)> = None;
    let consider = |order: Order, work: &mut u64, found: &mut Option<(Score, Order, Layout)>| {
        let layout = problem.place(&order, work);
        let score = score(problem, &layout);
        if found.as_ref().is_none_or(|f| better(&score, &f.0)) {
            *found = Some((score, order, layout));
        }
    };
    let n = pieces.len();
    // How many orders may be tried. A few pieces may be tried in all orders.
    let mut runs = if n <= EVERY { usize::MAX } else { (MOST_PLACED / n.max(1)).max(3) };
    for keys in 0..8 {
        let mut sorted = pieces.clone();
        sorted.sort_by(|&(a, _), &(b, _)| {
            let (x, y) = (measure(problem, a, keys), measure(problem, b, keys));
            y.iter().zip(&x).map(|(p, q)| p.total_cmp(q)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
        });
        for rule in RULES {
            if work < BUDGET && runs > 0 {
                runs -= 1;
                consider(Order { pieces: sorted.clone(), fixed: vec![None; n], rule }, &mut work, &mut found);
            }
        }
    }
    if n <= EVERY {
        let mut order: Vec<usize> = (0..n).collect();
        loop {
            for rule in RULES {
                if work < BUDGET {
                    let pieces = order.iter().map(|&i| pieces[i]).collect();
                    consider(Order { pieces, fixed: vec![None; n], rule }, &mut work, &mut found);
                }
            }
            if !next_permutation(&mut order) {
                break;
            }
        }
    }
    let mut random = Numbers(0x2545_f491_4f6c_dd1d);
    let bound = bound(problem);
    for _ in 0..ROUNDS {
        let Some((score_now, order, layout)) = &found else { break };
        // Nothing left to gain: everything is in the first containers that hold it and no open extent can shrink.
        if work >= BUDGET
            || runs == 0
            || n < 2
            || layout.left.is_empty() && score_now[1] <= 1.0 && score_now[2] <= bound + 1e-6
        {
            break;
        }
        runs -= 1;
        let (now, mut changed) = (*score_now, order.clone());
        match random.below(6) {
            0 => {
                let (a, b) = (random.below(n), random.below(n));
                changed.pieces.swap(a, b);
                changed.fixed.swap(a, b);
            }
            1 => {
                let from = random.below(n);
                let to = random.below(from + 1);
                changed.pieces[to..=from].rotate_right(1);
                changed.fixed[to..=from].rotate_right(1);
            }
            2 => {
                let at = random.below(n);
                changed.fixed[at] = if random.below(3) == 0 { None } else { Some(random.below(6)) };
            }
            3 => {
                // What found no room goes to the front.
                if let Some(&lost) = layout.left.get(random.below(layout.left.len()))
                    && let Some(at) = changed.pieces.iter().position(|&p| p == lost)
                {
                    let to = random.below(at + 1);
                    changed.pieces[to..=at].rotate_right(1);
                    changed.fixed[to..=at].rotate_right(1);
                }
            }
            4 => changed.rule = RULES[random.below(RULES.len())],
            _ => {
                // All that found no room go to the front at once ("squeaky wheel").
                let lost = |p: &(usize, u32)| layout.left.contains(p);
                let mut both: Vec<_> = changed.pieces.drain(..).zip(changed.fixed.drain(..)).collect();
                both.sort_by_key(|(p, _)| !lost(p));
                (changed.pieces, changed.fixed) = both.into_iter().unzip();
            }
        }
        let layout = problem.place(&changed, &mut work);
        let next = score(problem, &layout);
        // A change that is as good stays: the search walks over flat ground.
        if !better(&now, &next) {
            found = Some((next, changed, layout));
        }
    }
    found.map(|f| f.2).unwrap_or_default()
}

/// The least that the extents along open axes can be: the largest side of a piece that must lie along it, and all volume
/// on the whole cross-section.
fn bound(problem: &Problem) -> f64 {
    let Some(axis) = problem.bins.first().and_then(|b| b.open) else { return 0.0 };
    let room = problem.bins[0].room;
    let others = room[(axis + 1) % 3] * room[(axis + 2) % 3];
    let mut volume = 0.0;
    let mut longest: f64 = 0.0;
    for item in &problem.items {
        volume += f64::from(item.count) * (0..3).map(|a| item.size[a] + problem.inflate[a]).product::<f64>();
        longest = longest.max(item.turned.iter().fold(f64::INFINITY, |m: f64, t| m.min(t.size[axis])));
    }
    (volume / others - problem.inflate[axis]).max(longest)
}

/// The numbers by which the pieces are sorted, largest first.
fn measure(problem: &Problem, item: usize, keys: usize) -> [f64; 2] {
    let s = problem.items[item].size;
    let volume = s[0] * s[1] * s[2];
    let longest = s[0].max(s[1]).max(s[2]);
    let smallest = s[0].min(s[1]).min(s[2]);
    let base = volume / smallest;
    let sturdy = if problem.items[item].fragile { 0.0 } else { 1.0 };
    match keys {
        0 => [volume, longest],
        1 => [longest, volume],
        2 => [base, volume],
        3 => [s[2], base],
        4 => [s[0] + s[1] + s[2], volume],
        5 => [0.0, 0.0],
        // The fragile ones last, so that they end up on top.
        6 => [sturdy, volume],
        _ => [sturdy, base],
    }
}

fn next_permutation(order: &mut [usize]) -> bool {
    let Some(at) = order.windows(2).rposition(|w| w[0] < w[1]) else { return false };
    let Some(swap) = order.iter().rposition(|&v| v > order[at]) else { return false };
    order.swap(at, swap);
    order[at + 1..].reverse();
    true
}
