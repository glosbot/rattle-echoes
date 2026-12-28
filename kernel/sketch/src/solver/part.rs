// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solves one part of a sketch: numbers that depend on each other through equations.

use super::Link;
use super::equations::{Equation, Slot, Space, Term};
use super::rows::{Basis, length, solve_symmetric};
use super::system::System;
use super::track::{BEYOND, View};

/// An equation holds when it is missed by no more than this: a millionth of a micrometre.
pub const HOLDS: f64 = 1e-9;

/// No solution may lie farther from the start than so many times the size of what is solved. Such a place only comes out
/// where rules can hold nowhere, such as two parallel lines that shall meet.
const FAR: f64 = 1e6;

/// Equations between unknowns, and where the unknowns start.
struct Problem<'a> {
    system: &'a System<'a>,
    equations: Vec<&'a Equation>,
    space: Space,
    start: Vec<f64>,
    /// 0 for unknowns that nobody placed, whose way does not count, and 1 for all others.
    counts: Vec<f64>,
    /// How far each unknown may go in one step: a place on a curve goes along a part of it only.
    strides: Vec<f64>,
    /// The contacts that belong to it, whose shortest ways have to be shorter than their neighbours. Empty when that is
    /// left to the next round.
    contacts: Vec<usize>,
    /// How far an unknown may go from its start, see `FAR`.
    reach: f64,
}

/// Why a part has no solution.
pub struct Conflict {
    pub links: Vec<Link>,
    /// By how much the worst of them is missed at the best compromise.
    pub gap: f64,
}

/// The largest miss. One that is not a number is endless: the direction of a line without a length, for example, fits no
/// rule at all.
pub fn worst(misses: &[f64]) -> f64 {
    misses.iter().fold(0.0, |worst, miss| if miss.is_nan() { f64::INFINITY } else { f64::max(worst, miss.abs()) })
}

/// For each number the one it follows and the difference to it. The last entry stands for zero, which everything
/// follows that cannot move.
struct Followers(Vec<(usize, f64)>);

impl Followers {
    fn leader(&self, slot: Slot) -> (usize, f64) {
        let (mut at, mut difference) = (slot, 0.0);
        while self.0[at].0 != at {
            difference += self.0[at].1;
            at = self.0[at].0;
        }
        (at, difference)
    }

    /// Lets `b` be `a + by`. False when they are tied to each other already and differ by something else.
    fn tie(&mut self, a: usize, b: usize, by: f64) -> bool {
        let ((a, from_a), (b, from_b)) = (self.leader(a), self.leader(b));
        let difference = from_a + by - from_b;
        if a == b {
            return difference.abs() <= HOLDS;
        }
        let zero = self.0.len() - 1;
        if b == zero {
            self.0[a] = (b, -difference)
        } else {
            self.0[b] = (a, difference)
        }
        true
    }
}

/// Solves the equations with these numbers; `slots` are the unknowns in them. Gives the new values of `slots`.
pub fn solve(system: &System, equations: &[usize], slots: &[Slot], contacts: &[usize]) -> Result<Vec<f64>, Conflict> {
    if let Some(mut problem) = reduce(system, equations, slots) {
        problem.contacts = contacts.iter().copied().filter(|&contact| system.contacts[contact].is_foot()).collect();
        let mut values = problem.solve();
        if values.is_none() && !problem.contacts.is_empty() {
            problem.contacts.clear();
            values = problem.solve();
        }
        if let Some(values) = values {
            return Ok(slots.iter().map(|&slot| problem.space.at(slot, &values)).collect());
        }
    }
    let whole = all(system, equations, slots);
    let values = whole.compromise();
    if let Some(values) = whole.improve(&values, &vec![0.0; equations.len()]) {
        return Ok(whole.closest(values));
    }
    Err(name(system, equations, slots, &whole.misses(&values)))
}

/// Finds out which constraints and dimensions a conflict is about: those that the best compromise misses.
fn name(system: &System, equations: &[usize], slots: &[Slot], misses: &[f64]) -> Conflict {
    let total = length(misses);
    let limit = if total.is_finite() { (1e-6 * total).max(1e-8) } else { f64::MAX };
    let mut links = Vec::new();
    let mut large = Vec::new();
    for (&equation, &miss) in equations.iter().zip(misses) {
        if !(miss.abs() <= limit) {
            links.extend(system.equations[equation].link);
            large.push(miss);
        }
    }
    let can_hold = |wanted: &dyn Fn(Link) -> bool| -> bool {
        let some: Vec<usize> =
            equations.iter().copied().filter(|&i| system.equations[i].link.is_none_or(wanted)).collect();
        reduce(system, &some, slots).is_some_and(|problem| {
            let zero = vec![0.0; problem.equations.len()];
            problem.improve(&problem.start, &zero).is_some()
        })
    };
    // The compromise may keep something that belongs to the conflict all the same. Then the ones that it misses can
    // hold together, and the conflict is about everything without which the rest can hold.
    if links.is_empty() || can_hold(&|link| links.contains(&link)) {
        let mut all: Vec<Link> = equations.iter().filter_map(|&i| system.equations[i].link).collect();
        all.dedup();
        let needed: Vec<Link> = all.iter().copied().filter(|&one| can_hold(&|link| link != one)).collect();
        links = if needed.is_empty() { all } else { needed };
    }
    Conflict { links, gap: worst(if large.is_empty() { misses } else { &large }) }
}

/// The part as it is, every number for itself.
fn all<'a>(system: &'a System, equations: &[usize], slots: &[Slot]) -> Problem<'a> {
    let mut space = Space { follows: system.start.iter().map(|&x| (None, x)).collect(), weights: Vec::new() };
    for &slot in slots {
        space.follows[slot] = (Some(space.weights.len()), 0.0);
        space.weights.push(system.weights[slot]);
    }
    let equations = equations.iter().map(|&i| &system.equations[i]).collect();
    let counts = slots.iter().map(|&slot| if system.follower[slot] { 0.0 } else { 1.0 }).collect();
    let start = slots.iter().map(|&slot| system.start[slot]).collect();
    let strides = slots.iter().map(|&slot| system.stride(slot)).collect();
    Problem { system, equations, space, start, counts, strides, contacts: Vec::new(), reach: 0.0 }.with_reach()
}

/// Carries out all equations that only tie one number to another or to a value, so that the numbers they tie move as
/// one and are equal to the last bit. `None` when two of these equations contradict each other.
fn reduce<'a>(system: &'a System, equations: &[usize], slots: &[Slot]) -> Option<Problem<'a>> {
    let zero = system.start.len();
    let mut followers = Followers((0..=zero).map(|slot| (slot, 0.0)).collect());
    for slot in 0..zero {
        if !system.free[slot] {
            followers.0[slot] = (zero, system.start[slot]);
        }
    }
    let mut others = Vec::new();
    for equation in equations.iter().map(|&i| &system.equations[i]) {
        let tied = match equation.terms[..] {
            // What is worked out from others cannot follow.
            [.., (_, Term::Slot(a))] | [(_, Term::Slot(a)), ..] if a >= BEYOND => {
                others.push(equation);
                true
            }
            [(1.0, Term::Slot(b))] => followers.tie(zero, b, equation.value),
            [(factor, Term::Slot(b))] => followers.tie(zero, b, equation.value / factor),
            [(1.0, Term::Slot(b)), (-1.0, Term::Slot(a))] => followers.tie(a, b, equation.value),
            _ => {
                others.push(equation);
                true
            }
        };
        if !tied {
            return None;
        }
    }
    let mut space = Space { follows: system.start.iter().map(|&x| (None, x)).collect(), weights: Vec::new() };
    // Together the numbers start at the mean of where they are, and are as heavy as all of them.
    let mut column = vec![usize::MAX; zero];
    let (mut counts, mut strides) = (Vec::new(), Vec::new());
    let (mut firsts, mut sums, mut weights): (Vec<f64>, Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new(), Vec::new());
    for &slot in slots {
        let (leader, difference) = followers.leader(slot);
        if leader == zero {
            space.follows[slot] = (None, difference);
            continue;
        }
        if column[leader] == usize::MAX {
            column[leader] = weights.len();
            firsts.push(system.start[slot] - difference);
            sums.push(0.0);
            weights.push(0.0);
            counts.push(0.0);
            strides.push(f64::INFINITY);
        }
        let i = column[leader];
        space.follows[slot] = (Some(i), difference);
        strides[i] = strides[i].min(system.stride(slot));
        // Places on curves begin where they belong, other followers anywhere.
        let far = system.follower[slot] && system.stride(slot) == f64::INFINITY;
        let reach = system.weights[slot] * if far { 1e3 } else { 1.0 };
        let weight = 1.0 / (reach * reach);
        sums[i] += weight * (system.start[slot] - difference - firsts[i]);
        weights[i] += weight;
        if !system.follower[slot] {
            counts[i] = 1.0;
        }
    }
    let start = (0..weights.len()).map(|i| firsts[i] + sums[i] / weights[i]).collect();
    space.weights = weights.iter().map(|weight| 1.0 / weight.sqrt()).collect();
    let contacts = Vec::new();
    Some(Problem { system, equations: others, space, start, counts, strides, contacts, reach: 0.0 }.with_reach())
}

impl Problem<'_> {
    /// Sets how far it may go: the part, the whole sketch or a millimetre, whatever is largest, `FAR` times.
    fn with_reach(mut self) -> Self {
        self.reach = FAR * self.size().max(self.system.spread()).max(1.0);
        self
    }

    fn is_near(&self, values: &[f64]) -> bool {
        values.iter().zip(&self.start).all(|(value, start)| (value - start).abs() <= self.reach)
    }

    fn misses(&self, values: &[f64]) -> Vec<f64> {
        let view = View::new(&self.system.known, &self.space, values);
        self.equations.iter().map(|equation| equation.off(&view)).collect()
    }

    fn slopes(&self, values: &[f64]) -> Vec<Vec<(usize, f64)>> {
        let view = View::new(&self.system.known, &self.space, values);
        self.equations.iter().map(|equation| equation.miss(&view).1).collect()
    }

    fn numbers(&self, values: &[f64]) -> Vec<f64> {
        (0..self.space.follows.len()).map(|slot| self.space.at(slot, values)).collect()
    }

    fn moved(&self, values: &[f64], step: &[f64], part: f64) -> Vec<f64> {
        (0..values.len()).map(|i| values[i] + self.space.weights[i] * part * step[i]).collect()
    }

    /// The part of a step that keeps within the strides, at most 1.
    fn part(&self, step: &[f64]) -> f64 {
        let part = |i: usize| self.strides[i] / (self.space.weights[i] * step[i]).abs();
        (0..step.len()).map(part).fold(1.0, f64::min)
    }

    /// How far the values are from the start.
    fn way(&self, values: &[f64]) -> Vec<f64> {
        (0..values.len()).map(|i| (self.start[i] - values[i]) / self.space.weights[i]).collect()
    }

    /// The same for those unknowns whose way counts.
    fn counted(&self, values: &[f64]) -> Vec<f64> {
        self.way(values).iter().zip(&self.counts).map(|(way, counts)| way * counts).collect()
    }

    fn solve(&self) -> Option<Vec<f64>> {
        if self.equations.is_empty() {
            return Some(self.start.clone());
        }
        let far = |values: &Vec<f64>| length(&self.counted(values));
        let nearer = |one: Option<Vec<f64>>, two: Option<Vec<f64>>| match (one, two) {
            (Some(one), Some(two)) => Some(if far(&two) < far(&one) { two } else { one }),
            (one, two) => one.or(two),
        };
        // The straight way does not always lead to the nearest solution, least of all when the sketch is close to a
        // place where it can turn over.
        let straight = self.improve(&self.start, &vec![0.0; self.equations.len()]);
        let mut found = nearer(straight, self.on_a_leash());
        if found.as_ref().is_none_or(|values| far(values) > length(&self.misses(&self.start))) {
            found = nearer(found, self.step_by_step());
        }
        Some(self.closest(found.or_else(|| self.start_beside())?))
    }

    /// Weighs the way from the start against how much the equations are missed, at first in favour of a short way, then
    /// more and more in favour of the equations.
    fn on_a_leash(&self) -> Option<Vec<f64>> {
        let count = self.equations.len();
        let mut values = self.start.clone();
        let mut leash = 1.0;
        for _ in 0..25 {
            let slopes = self.slopes(&values);
            let way = self.way(&values);
            let mut rows = vec![vec![0.0; values.len()]; count];
            for (row, entries) in rows.iter_mut().zip(&slopes) {
                for &(column, slope) in entries {
                    row[column] += slope;
                }
            }
            let product = |row: &[f64], entries: &[(usize, f64)]| -> f64 {
                entries.iter().map(|&(column, slope)| row[column] * slope).sum()
            };
            let mut matrix: Vec<Vec<f64>> =
                rows.iter().map(|row| slopes.iter().map(|entries| product(row, entries)).collect()).collect();
            for (i, row) in matrix.iter_mut().enumerate() {
                row[i] += leash;
            }
            let misses = self.misses(&values);
            let right = slopes.iter().zip(&misses).map(|(entries, miss)| -miss - product(&way, entries)).collect();
            let shares = solve_symmetric(matrix, right)?;
            let mut step = vec![0.0; values.len()];
            for (entries, share) in slopes.iter().zip(&shares) {
                for &(column, slope) in entries {
                    step[column] += slope * share;
                }
            }
            values = self.moved(&self.start, &step, 1.0);
            leash *= 0.4;
        }
        self.improve(&values, &vec![0.0; count])
    }

    /// Goes from these values to near ones where every equation is missed by `target`, each time by the shortest step
    /// that would do if nothing were curved.
    fn improve(&self, values: &[f64], target: &[f64]) -> Option<Vec<f64>> {
        let off = |values: &[f64]| -> Vec<f64> {
            self.misses(values).iter().zip(target).map(|(miss, target)| target - miss).collect()
        };
        let mut values = values.to_vec();
        let mut left = off(&values);
        for _ in 0..100 {
            if worst(&left) <= 1e-13 {
                break;
            }
            let basis = Basis::new(&self.slopes(&values), values.len(), 1e-9);
            let step = basis.reach(&left);
            let whole = self.part(&step);
            let mut part = whole;
            let better = loop {
                let next = self.moved(&values, &step, part);
                let rest = off(&next);
                if length(&rest) < (1.0 - 0.1 * part) * length(&left) {
                    break Some((next, rest));
                }
                part *= 0.5;
                // So close to the solution a whole step fails only because numbers have an end.
                if part < 1e-3 * whole || worst(&left) <= 0.1 * HOLDS {
                    break None;
                }
            };
            let Some(better) = better else { break };
            (values, left) = better;
        }
        let numbers = self.numbers(&values);
        let sound = self.system.has_radii(&numbers) && self.system.has_feet(&self.contacts, &numbers);
        (worst(&left) <= HOLDS && sound && self.is_near(&values)).then_some(values)
    }

    /// Some starts do not tell in which direction to go, such as points in one line that shall form a triangle, and from
    /// some a circle would shrink to nothing. Then a start beside it helps. The pattern is always the same.
    fn start_beside(&self) -> Option<Vec<f64>> {
        let zero = vec![0.0; self.equations.len()];
        let size = self.size();
        let mut turn = 0.0f64;
        for share in [1e-4, 1e-2, 3e-2, 1e-1, 3e-1, 1.0] {
            let mut pattern = Vec::new();
            for _ in 0..self.start.len() {
                turn = (turn + 0.618_033_988_749_894_9).fract();
                pattern.push((turn - 0.5) * share * size);
            }
            for &radius in &self.system.positive {
                if let (Some(column), _) = self.space.follows[radius] {
                    pattern[column] = share * size;
                }
            }
            let found = self.improve(&self.moved(&self.start, &pattern, 1.0), &zero);
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// The size of what the part consists of.
    fn size(&self) -> f64 {
        let misses = worst(&self.misses(&self.start));
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for &value in &self.start {
            (low, high) = (low.min(value), high.max(value));
        }
        let size = high - low;
        if misses.is_finite() { size.max(misses) } else { size }.max(1e-3)
    }

    /// Lets the equations go from what holds now to what shall hold, in small steps.
    fn step_by_step(&self) -> Option<Vec<f64>> {
        let misses = self.misses(&self.start);
        if misses.iter().any(|miss| !miss.is_finite()) {
            return None;
        }
        let mut values = self.start.clone();
        let (mut done, mut step) = (0.0, 0.05);
        while done < 1.0 {
            let next = f64::min(done + step, 1.0);
            let target: Vec<f64> = misses.iter().map(|miss| (1.0 - next) * miss).collect();
            match self.improve(&values, &target) {
                Some(better) => {
                    (values, done) = (better, next);
                    step *= 1.5;
                }
                None => step *= 0.5,
            }
            if step < 1e-4 {
                return None;
            }
        }
        Some(values)
    }

    /// Of all solutions near this one, the one closest to the start.
    fn closest(&self, mut values: Vec<f64>) -> Vec<f64> {
        let zero = vec![0.0; self.equations.len()];
        let size = self.size();
        for _ in 0..50 {
            let way = self.counted(&values);
            let slopes = self.slopes(&values);
            let basis = Basis::new(&slopes, values.len(), 1e-9);
            let along = basis.along(&way);
            if length(&along) <= 1e-9 + 1e-7 * length(&way) {
                break;
            }
            let nearer = |step: &[f64]| {
                let whole = self.part(step);
                let mut part = whole;
                while part > 1e-3 * whole {
                    let next = self.improve(&self.moved(&values, step, part), &zero);
                    if let Some(next) = next.filter(|next| length(&self.counted(next)) < length(&way)) {
                        return Some(next);
                    }
                    part *= 0.5;
                }
                None
            };
            let step = self.step_along(&values, &slopes, &basis, &way, &along, size);
            let Some(next) = nearer(&step).or_else(|| nearer(&along)) else { break };
            values = next;
        }
        values
    }

    /// The step along the solutions that would end at the closest one if they were bent the same everywhere: Newton's
    /// step, by conjugate gradients (Nocedal and Wright, Numerical Optimization, algorithm 7.1).
    fn step_along(
        &self,
        values: &[f64],
        slopes: &[Vec<(usize, f64)>],
        basis: &Basis,
        way: &[f64],
        along: &[f64],
        size: f64,
    ) -> Vec<f64> {
        let factors = basis.factors(way);
        let pull = |slopes: &[Vec<(usize, f64)>]| {
            let mut sum = vec![0.0; values.len()];
            for (row, factor) in slopes.iter().zip(&factors).filter(|(_, factor)| **factor != 0.0) {
                for &(column, slope) in row {
                    sum[column] += factor * slope;
                }
            }
            sum
        };
        let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
        let here = pull(slopes);
        let bent = |v: &[f64]| {
            let small = 1e-8 * size / length(v);
            let there = pull(&self.slopes(&self.moved(values, v, small)));
            let all: Vec<f64> = (0..v.len()).map(|i| self.counts[i] * v[i] + (there[i] - here[i]) / small).collect();
            basis.along(&all)
        };
        let mut step = vec![0.0; values.len()];
        let mut rest = along.to_vec();
        let mut search = rest.clone();
        let first = dot(&rest, &rest);
        let enough = first * (first.sqrt() / length(way)).min(0.25);
        for _ in 0..values.len().min(30) {
            let bend = bent(&search);
            let (left, bow) = (dot(&rest, &rest), dot(&search, &bend));
            if !(bow > 1e-6 * dot(&search, &search)) {
                break;
            }
            let part = left / bow;
            for i in 0..step.len() {
                step[i] += part * search[i];
                rest[i] -= part * bend[i];
            }
            let next = dot(&rest, &rest);
            if next <= enough {
                break;
            }
            for (own, rest) in search.iter_mut().zip(&rest) {
                *own = rest + next / left * *own;
            }
        }
        if length(&step) > 0.0 { step } else { along.to_vec() }
    }

    /// The values that miss the equations least, by the sum of the squares.
    fn compromise(&self) -> Vec<f64> {
        let columns = self.start.len();
        let mut values = self.start.clone();
        let mut misses = self.misses(&values);
        let mut damping = 1e-3;
        for _ in 0..500 {
            let mut matrix = vec![vec![0.0; columns]; columns];
            let mut right = vec![0.0; columns];
            for (row, miss) in self.slopes(&values).iter().zip(&misses) {
                for &(i, a) in row {
                    right[i] -= a * miss;
                    for &(j, b) in row {
                        matrix[i][j] += a * b;
                    }
                }
            }
            if !(length(&right) > 1e-14 * (1.0 + length(&misses))) {
                break;
            }
            let mut better = None;
            while better.is_none() && damping < 1e12 {
                let mut damped = matrix.clone();
                for (i, row) in damped.iter_mut().enumerate() {
                    row[i] += damping;
                }
                better = solve_symmetric(damped, right.clone())
                    .map(|step| self.moved(&values, &step, 1.0))
                    .map(|next| (self.misses(&next), next))
                    .filter(|(rest, _)| length(rest) < length(&misses));
                damping *= if better.is_some() { 0.2 } else { 4.0 };
            }
            let Some((rest, next)) = better else { break };
            (misses, values) = (rest, next);
            damping = damping.max(1e-12);
        }
        values
    }
}
