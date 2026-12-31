// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The search for the smoothest curve, for ends at (0, 0) and (1, 0).
//!
//! What is searched is how the direction turns along the curve, as a polynomial of its length. So the curve runs at an
//! even speed by itself, and the integral of the bend is a sum of squares. That the curve arrives, and the ends, are
//! conditions. Newton's method finds where the integral cannot get lower without breaking them (sequential quadratic
//! programming), and the last step proves that it is lowest there and not only level.

use super::Fair;
use super::dense::{Reflections, dot, gauss, legendre, solve};
use num::{Error, Result};

/// What is asked of a curve from (0, 0) to (1, 0).
pub struct Ends {
    /// The angles from the straight way to the directions at both ends, in radians, above 0 to the left.
    pub angles: [Option<f64>; 2],
    /// The bends there, above 0 for a curve that turns left.
    pub bends: [Option<f64>; 2],
    /// How long the curve is, above 1. None leaves it open.
    pub length: Option<f64>,
}

/// A curve by the way in which its direction turns.
pub struct Turning {
    /// The factors of the polynomials of Legendre whose sum is the angle.
    angle: Vec<f64>,
    /// How long the curve is.
    pub length: f64,
    /// The integral that is as low as it can be.
    pub integral: f64,
}

/// A place on the curve, and some behind it.
pub struct Mark {
    /// The place itself.
    pub place: [f64; 2],
    /// The angle of the direction there.
    pub angle: f64,
    /// The bend there.
    pub bend: f64,
    /// Places before the next mark.
    pub inner: Vec<[f64; 2]>,
}

/// How many polynomials are tried. Each time their last factors tell whether they were enough.
const COUNTS: [usize; 4] = [20, 40, 80, 120];
/// The last factors have to be below this, as a part of the largest one.
const TAIL: f64 = 1e-11;
/// The most steps of one search from one guess.
const STEPS: usize = 100;
/// The most that all searches for one curve may cost, counted in cubes of the number of polynomials: about a second.
const MOST: f64 = 1.5e8;
/// A step shorter than this doubles its digits with the next one, so that the next one is the last.
const LAST: f64 = 1e-7;
/// A curve that gets longer than so many times the way between its ends gets longer without an end.
const LONGEST: f64 = 50.0;
/// How much longer or shorter a curve becomes in one stride on the way to a given length, as a part of itself.
const STRIDE: f64 = 0.04;

/// The smoothest curve in the neighbourhood of the calmest guess.
///
/// A curve of a given length begins as Euler's spiral, whose length is the calmest one, and gets longer or shorter in
/// strides. When the polynomials are too few for a stride, or for the last curve, there are more from there on.
pub fn find(ends: &Ends, kind: Fair) -> Result<Turning> {
    let ([first, last, bow], long) = guess(ends);
    let mut left = MOST;
    let mut size = 0;
    let mut table = Table::new(COUNTS[size], kind);
    // 4 s (1 - s) is 2/3 of the first polynomial less 2/3 of the third one
    let mut angle = vec![(first + last) / 2.0 + bow * 2.0 / 3.0, (last - first) / 2.0, -bow * 2.0 / 3.0];
    let mut length = long;
    let mut stride = STRIDE;
    // Whether the angle belongs to a curve that was found, of this length
    let mut is_found = false;
    loop {
        let next = match ends.length {
            Some(wanted) if is_found => {
                // Near the straight way it is the way beyond it that counts
                let step = (stride * (length - 1.0).min(1.0) * 4.0).max(1e-6).min(stride * length);
                let is_near = (wanted - length).abs() <= step;
                if is_near { wanted } else { length + step * (wanted - length).signum() }
            }
            _ => length,
        };
        let fixed = ends.length.map(|_| next);
        let error = match search(&table, ends, fixed, &angle, next, &mut left) {
            Ok(found) if ends.length.is_none_or(|wanted| wanted == next) => {
                let most = found.angle.iter().map(|x| x.abs()).fold(1.0, f64::max);
                if found.angle[table.count - 4..].iter().all(|x| x.abs() < TAIL * most) {
                    return Ok(found);
                }
                (angle, length, is_found) = (found.angle, found.length, true);
                Error::limit("a smoothest curve with such sharp turns")
            }
            Ok(found) => {
                (angle, length, is_found) = (found.angle, next, true);
                stride = (stride * 1.5).min(STRIDE);
                continue;
            }
            Err(error) => {
                if is_found && ends.length.is_some_and(|wanted| wanted != length) && stride > 0.01 * STRIDE {
                    stride *= 0.25;
                    continue;
                }
                error
            }
        };
        size += 1;
        if size == COUNTS.len() || left <= 0.0 {
            return Err(error);
        }
        table = Table::new(COUNTS[size], kind);
        stride = STRIDE;
    }
}

/// The curve with an even change of its bend (Euler's spiral) between the ends, as a first guess: the angles at both ends
/// and how much the angle in the middle differs from the straight line between them, and its length.
fn guess(ends: &Ends) -> ([f64; 3], f64) {
    // An end that is free continues an arc, or mirrors the other one
    let [first, last] = match ends.angles {
        [Some(a), Some(b)] => [a, b],
        [Some(a), None] => [a, -a],
        [None, Some(b)] => [-b, b],
        [None, None] => [0.0, 0.0],
    };
    let rule = gauss(40);
    let angle = |s: f64, bow: f64| first + (last - first) * s + bow * 4.0 * s * (1.0 - s);
    // The bow with which the curve arrives on the line: Newton's method from the parabola, which is always near
    let mut bow = -0.75 * (first + last);
    for _ in 0..50 {
        let (mut miss, mut slope) = (0.0, 0.0);
        for &(s, w) in &rule {
            let (sin, cos) = angle(s, bow).sin_cos();
            miss += w * sin;
            slope += w * cos * 4.0 * s * (1.0 - s);
        }
        let step = (miss / slope).clamp(-0.5, 0.5);
        if !step.is_finite() {
            break;
        }
        bow -= step;
        if step.abs() < 1e-13 {
            break;
        }
    }
    let ahead: f64 = rule.iter().map(|&(s, w)| w * angle(s, bow).cos()).sum();
    // Directions that turn far back give no spiral that arrives: then the search has to do more
    let length = if ahead > 0.1 { 1.0 / ahead } else { 10.0 };
    ([first, last, bow], length)
}

/// The polynomials and their derivatives at the places where the integrals are summed up.
struct Table {
    kind: Fair,
    count: usize,
    /// Every place with its weight.
    rule: Vec<(f64, f64)>,
    /// The values at every place.
    values: Vec<Vec<f64>>,
    /// The derivative that the integral is made of, at every place.
    turns: Vec<Vec<f64>>,
    /// Values and first derivatives at both ends.
    ends: [[Vec<f64>; 2]; 2],
    /// The integral of the squares as a matrix, for a curve of the length 1.
    square: Vec<Vec<f64>>,
    /// The size in which each factor is counted, so that all have about the same weight in the integral.
    sizes: Vec<f64>,
}

/// The factors of the derivative of a sum of polynomials of Legendre by the share of the length, from 0 to 1.
fn slope(factors: &[f64]) -> Vec<f64> {
    let count = factors.len();
    let mut result = vec![0.0; count + 2];
    for k in (0..count.saturating_sub(1)).rev() {
        let n = k as f64;
        result[k] = (2.0 * n + 1.0) * (factors[k + 1] * 2.0 + result[k + 2] / (2.0 * n + 5.0));
    }
    result.truncate(count);
    result
}

impl Table {
    fn new(count: usize, kind: Fair) -> Table {
        let rule = gauss(2 * count + 10);
        let values: Vec<Vec<f64>> = rule.iter().map(|&(s, _)| legendre(2.0 * s - 1.0, count)).collect();
        // Column by column: the derivative of one polynomial is a sum of the others
        let derivative = |order: usize| -> Vec<Vec<f64>> {
            (0..count)
                .map(|j| {
                    let mut factors = vec![0.0; count];
                    factors[j] = 1.0;
                    (0..order).for_each(|_| factors = slope(&factors));
                    factors
                })
                .collect()
        };
        let order = if kind == Fair::LeastBend { 1 } else { 2 };
        let (first, own) = (derivative(1), derivative(order));
        let at = |row: &[f64], factors: &[Vec<f64>]| factors.iter().map(|column| dot(row, column)).collect::<Vec<_>>();
        let turns: Vec<Vec<f64>> = values.iter().map(|row| at(row, &own)).collect();
        let ends = [-1.0, 1.0].map(|x| {
            let row = legendre(x, count);
            let slope = at(&row, &first);
            [row, slope]
        });
        // The polynomials stand square to each other: the integral of the square of the one of degree k is 1 / (2 k + 1)
        let square: Vec<Vec<f64>> = (0..count)
            .map(|i| {
                let sum = |j: usize| (0..count).map(|k| own[i][k] * own[j][k] / (2 * k + 1) as f64).sum();
                (0..count).map(sum).collect()
            })
            .collect();
        let sizes = square.iter().enumerate().map(|(i, row)| 1.0 / row[i].sqrt().max(1.0)).collect();
        Table { kind, count, rule, values, turns, ends, square, sizes }
    }

    /// How the integral shrinks when the curve grows.
    fn power(&self) -> f64 {
        if self.kind == Fair::LeastBend { 1.0 } else { 3.0 }
    }
}

/// Newton's method from a first guess. `fixed` is the length that the curve has to have.
fn search(
    table: &Table,
    ends: &Ends,
    fixed: Option<f64>,
    angle: &[f64],
    length: f64,
    left: &mut f64,
) -> Result<Turning> {
    let count = table.count;
    let mut angle = angle.to_vec();
    angle.resize(count, 0.0);
    let mut state = State { angle, length };
    let mut leaps = 0;
    let mut penalty = 1.0f64;
    for _ in 0..STEPS {
        *left -= (count as f64).powi(3);
        if *left < 0.0 {
            return Err(Error::limit("the search for this smoothest curve takes too long"));
        }
        let now = state.measured(table, ends, fixed);
        // All in the sizes of the table
        let slopes: Vec<Vec<f64>> = now.slopes.iter().map(|row| table.sized(row)).collect();
        let parts = Reflections::new(&slopes)
            .ok_or_else(|| Error::refused("the ends of the smoothest curve contradict each other"))?;
        let mut push = table.sized(&now.push);
        parts.turn(&mut push);
        let forces = parts.factors(&push);
        let matrix = state.matrix(table, &forces);
        let mut turned: Vec<Vec<f64>> = matrix;
        turned.iter_mut().for_each(|row| parts.turn(row));
        let mut turned = across(&turned);
        turned.iter_mut().for_each(|row| parts.turn(row));

        let seen = parts.seen(&now.misses.iter().map(|x| -x).collect::<Vec<_>>());
        let known = slopes.len();
        let right: Vec<f64> = (known..=count).map(|i| -push[i] - dot(&turned[i][..known], &seen)).collect();
        let mut inner: Vec<Vec<f64>> = turned[known..].iter().map(|row| row[known..].to_vec()).collect();
        // Where the integral does not rise in all directions, a stiffer matrix still shows the way down
        let mut stiff = 0.0;
        let step = loop {
            if let Some(step) = solve(&inner, &right) {
                break step;
            }
            let more = if stiff == 0.0 { 1e-3 } else { 3.0 * stiff };
            for (i, row) in inner.iter_mut().enumerate() {
                row[i] += more;
            }
            stiff += more;
            if !(stiff < 1e12) {
                return Err(Error::broken("the search for a smoothest curve left the numbers"));
            }
        };
        let is_there = dot(&step, &step) + dot(&seen, &seen) < LAST * LAST;
        if is_there && stiff > 0.0 {
            // Level here, but not lowest: beside this curve lies a smoother one, mostly one on each side
            leaps += 1;
            let Some(way) = lowest(&inner).filter(|_| leaps < 4) else {
                return Err(Error::refused("between these ends no curve is smoother than all others near it"));
            };
            let mut change = vec![0.0; known];
            change.extend(way);
            parts.back(&mut change);
            // Always to the same side: the one to which the first end turns
            let side = ends.angles[0].or(ends.angles[1]).unwrap_or(1.0);
            let part = if change[0] * side < 0.0 { -0.1 } else { 0.1 };
            state = state.moved(table, &change, part);
            continue;
        }
        let mut change = seen;
        change.extend(step);
        parts.back(&mut change);
        if is_there {
            let state = state.moved(table, &change, 1.0);
            let now = state.measured(table, ends, fixed);
            if !now.misses.iter().all(|x| x.abs() < 1e-11 * (1.0 + state.length)) {
                return Err(Error::broken("a smoothest curve does not arrive at its end"));
            }
            return Ok(Turning { integral: now.integral, angle: state.angle, length: state.length });
        }
        let far = dot(&change, &change).sqrt();
        // Not too far at once, and only while both the integral and what the conditions miss get lower together
        penalty = penalty.max(2.0 * forces.iter().map(|x| x.abs()).fold(0.0, f64::max));
        let cost = |now: &Measured| now.integral + penalty * now.misses.iter().map(|x| x.abs()).sum::<f64>();
        let (old, mut part) = (cost(&now), (2.0 / far).min(1.0));
        let next = loop {
            let next = state.moved(table, &change, part);
            if next.length > 0.1 {
                let there = next.measured(table, ends, fixed);
                if cost(&there) <= old + 1e-12 * (1.0 + old.abs()) {
                    break next;
                }
            }
            part *= 0.5;
            if part < 1e-9 {
                return Err(Error::refused("no curve between these ends is smoother than all others near it"));
            }
        };
        state = next;
        if state.length > LONGEST.max(4.0 * fixed.unwrap_or(0.0)) {
            return Err(Error::refused(
                "between these ends a curve gets smoother the longer it is: a smoothest one needs a given length",
            ));
        }
    }
    Err(Error::refused("no curve between these ends was found to be the smoothest"))
}

/// The direction in which a matrix with values above 0 grows least, found by solving with it again and again.
fn lowest(matrix: &[Vec<f64>]) -> Option<Vec<f64>> {
    let mut way = vec![1.0; matrix.len()];
    for _ in 0..40 {
        way = solve(matrix, &way)?;
        let size = dot(&way, &way).sqrt();
        way.iter_mut().for_each(|x| *x /= size);
    }
    Some(way)
}

/// Rows and columns exchanged.
fn across(rows: &[Vec<f64>]) -> Vec<Vec<f64>> {
    (0..rows.len()).map(|j| rows.iter().map(|row| row[j]).collect()).collect()
}

impl Table {
    /// Slopes by the factors and the length, as slopes by the sized factors.
    fn sized(&self, row: &[f64]) -> Vec<f64> {
        row.iter().enumerate().map(|(i, x)| x * self.sizes.get(i).copied().unwrap_or(1.0)).collect()
    }
}

struct State {
    angle: Vec<f64>,
    length: f64,
}

/// What a state is worth.
struct Measured {
    integral: f64,
    /// How the integral follows each factor and the length.
    push: Vec<f64>,
    /// What each condition misses.
    misses: Vec<f64>,
    /// How that follows each factor and the length.
    slopes: Vec<Vec<f64>>,
}

impl State {
    fn moved(&self, table: &Table, change: &[f64], part: f64) -> State {
        let angle = self.angle.iter().zip(change).zip(&table.sizes).map(|((x, by), size)| x + part * by * size);
        State { angle: angle.collect(), length: self.length + part * change[table.count] }
    }

    fn measured(&self, table: &Table, ends: &Ends, fixed: Option<f64>) -> Measured {
        let (count, long, power) = (table.count, self.length, table.power());
        let scale = long.powf(-power);
        let half: Vec<f64> = table.square.iter().map(|row| dot(row, &self.angle)).collect();
        // Summed from squares, so that it cannot be below 0
        let sum: f64 =
            table.rule.iter().zip(&table.turns).map(|(&(_, w), row)| w * dot(row, &self.angle).powi(2)).sum();
        let mut push: Vec<f64> = half.iter().map(|x| 2.0 * scale * x).collect();
        push.push(-power * scale * sum / long);

        let (mut ahead, mut aside) = (vec![0.0; count + 1], vec![0.0; count + 1]);
        for (&(_, w), row) in table.rule.iter().zip(&table.values) {
            let (sin, cos) = dot(row, &self.angle).sin_cos();
            for (j, value) in row.iter().enumerate() {
                ahead[j] -= long * w * sin * value;
                aside[j] += long * w * cos * value;
            }
            ahead[count] += w * cos;
            aside[count] += w * sin;
        }
        // Counted in the angle, not in the way, so that all conditions have one size
        let mut misses = vec![long * ahead[count] - 1.0, long * aside[count]];
        let mut slopes = vec![ahead, aside];
        for i in 0..2 {
            let [values, turns] = &table.ends[i];
            if let Some(angle) = ends.angles[i] {
                misses.push(dot(values, &self.angle) - angle);
                slopes.push(values.iter().copied().chain([0.0]).collect());
            }
            if let Some(bend) = ends.bends[i] {
                misses.push(dot(turns, &self.angle) - bend * long);
                slopes.push(turns.iter().copied().chain([-bend]).collect());
            }
        }
        if let Some(fixed) = fixed {
            misses.push(long - fixed);
            slopes.push((0..=count).map(|j| if j == count { 1.0 } else { 0.0 }).collect());
        }
        Measured { integral: scale * sum, push, misses, slopes }
    }

    /// How the slopes of the integral, less the forces times those of the conditions, change; in the sizes of the table.
    fn matrix(&self, table: &Table, forces: &[f64]) -> Vec<Vec<f64>> {
        let (count, long, power) = (table.count, self.length, table.power());
        let scale = long.powf(-power);
        let mut result: Vec<Vec<f64>> = vec![vec![0.0; count + 1]; count + 1];
        let half: Vec<f64> = table.square.iter().map(|row| dot(row, &self.angle)).collect();
        let sum: f64 =
            table.rule.iter().zip(&table.turns).map(|(&(_, w), row)| w * dot(row, &self.angle).powi(2)).sum();
        for i in 0..count {
            for j in 0..count {
                result[i][j] = 2.0 * scale * table.square[i][j];
            }
            result[i][count] = -2.0 * power * scale / long * half[i];
        }
        result[count][count] = power * (power + 1.0) * scale * sum / (long * long);
        for (&(_, w), row) in table.rule.iter().zip(&table.values) {
            let (sin, cos) = dot(row, &self.angle).sin_cos();
            // The second slopes of the way ahead and aside, times the forces that hold them
            let bent = long * w * (forces[0] * cos + forces[1] * sin);
            let grown = w * (forces[0] * sin - forces[1] * cos);
            for (i, a) in row.iter().enumerate() {
                for (j, b) in row.iter().enumerate().take(i + 1) {
                    result[i][j] += bent * a * b;
                    if j < i {
                        result[j][i] += bent * a * b;
                    }
                }
                result[i][count] += grown * a;
            }
        }
        for i in 0..count {
            result[count][i] = result[i][count];
        }
        for (i, row) in result.iter_mut().enumerate() {
            let own = table.sizes.get(i).copied().unwrap_or(1.0);
            for (j, x) in row.iter_mut().enumerate() {
                *x *= own * table.sizes.get(j).copied().unwrap_or(1.0);
            }
        }
        result
    }
}

impl Turning {
    /// The curve at `count` even steps, and at some shares of each step.
    pub fn places(&self, count: usize, shares: &[f64]) -> Vec<Mark> {
        let bends = slope(&self.angle);
        let angle = |s: f64| dot(&legendre(2.0 * s - 1.0, self.angle.len()), &self.angle);
        let rule = gauss(12);
        let ahead = |[x, y]: [f64; 2], from: f64, to: f64| {
            let (mut x, mut y) = (x, y);
            for &(s, w) in &rule {
                let (sin, cos) = angle(from + (to - from) * s).sin_cos();
                x += self.length * (to - from) * w * cos;
                y += self.length * (to - from) * w * sin;
            }
            [x, y]
        };
        let mut place = [0.0; 2];
        (0..=count)
            .map(|i| {
                let from = i as f64 / count as f64;
                let to = (i + 1) as f64 / count as f64;
                let own = place;
                let (mut before, mut inner) = (from, Vec::new());
                if i < count {
                    for share in shares {
                        let s = from + (to - from) * share;
                        place = ahead(place, before, s);
                        inner.push(place);
                        before = s;
                    }
                    place = ahead(place, before, to);
                }
                let bend = dot(&legendre(2.0 * from - 1.0, bends.len()), &bends) / self.length;
                Mark { place: own, angle: angle(from), bend, inner }
            })
            .collect()
    }
}
