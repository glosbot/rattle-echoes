// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a curve through points moves with these points: what a program that searches for places of the points needs.

use super::basis::{shares, span};
use super::fitted::{Condition, DEGREE, EXTRA, FASTER, STEPS, Shares, bending, mixed, places, spline, unit_shares};
use crate::Spline;
use num::Vec3;

/// The curve of `Spline::fitted` together with the way in which it follows its points and its end directions.
#[derive(Clone, Debug)]
pub struct Follows {
    /// The curve itself. It is worked out in another way than by `Spline::fitted`, several times faster, and differs from
    /// that one by rounding only.
    pub curve: Spline,
    points: Vec<Vec3>,
    bound: Bound,
    /// The unit direction of an end that has one, how fast the curve runs there, and how that speed follows each point.
    ends: [Option<(Vec3, f64, Vec<Vec3>)>; 2],
    /// Which condition is the speed at which end.
    speeds: [Option<usize>; 2],
}

/// How one value of a curve changes with what the curve hangs on.
#[derive(Clone, Debug)]
pub struct Pulls {
    /// For each point what it does to the value when it moves by 1 along x, along y and along z.
    pub points: Vec<[Vec3; 3]>,
    /// How much of a change of the unit vector of each end's direction arrives in the value.
    pub ends: [f64; 2],
}

impl Spline {
    /// `Spline::fitted`, and how it follows its points.
    pub fn follows(points: &[Vec3], closed: bool, ends: [Option<Vec3>; 2]) -> Result<Follows, &'static str> {
        if closed && ends != [None, None] {
            return Err("a closed curve has no ends with a direction");
        }
        let mut found = [None, None];
        if ends != [None, None] {
            let free = Bound::new(points, closed, [None, None])?;
            for (i, end) in ends.iter().enumerate() {
                if let Some(end) = end {
                    let way = end.unit().ok_or("an end direction has no length")?;
                    let (value, pulls) = free.value(points, i as f64, 1);
                    let along = value.unit().ok_or("the curve stands still at its end")?;
                    let slopes = pulls
                        .points
                        .iter()
                        .map(|pull| Vec3::new(along.dot(pull[0]), along.dot(pull[1]), along.dot(pull[2])) * FASTER);
                    found[i] = Some((way, value.length() * FASTER, slopes.collect()));
                }
            }
        }
        let speeds = [&found[0], &found[1]].map(|end| end.as_ref().map(|(way, speed, _)| *way * *speed));
        let bound = Bound::new(points, closed, speeds)?;
        let mut next = points.len();
        let mut number = |end: &Option<Vec3>| {
            end.map(|_| {
                next += 1;
                next - 1
            })
        };
        let numbers = [number(&speeds[0]), number(&speeds[1])];
        Ok(Follows {
            curve: spline(bound.net.clone(), points, closed),
            points: points.to_vec(),
            bound,
            ends: found,
            speeds: numbers,
        })
    }

    /// The first of the points that count at the parameter t, and for each of them its share in the point there and in
    /// the first, second and third derivative. Weights are left out of it.
    pub fn shares(&self, t: f64) -> (usize, Vec<[f64; 4]>) {
        let step = span(&self.knots, self.degree, t);
        let rows: [_; 4] = shares(&self.knots, self.degree, step, t);
        let column = |j: usize| [rows[0][j], rows[1][j], rows[2][j], rows[3][j]];
        (step - self.degree, (0..=self.degree).map(column).collect())
    }
}

impl Follows {
    /// What the derivative of an order from 0 to 3 at the parameter t does when points or end directions move.
    pub fn at(&self, t: f64, order: usize) -> Pulls {
        let (_, mut pulls) = self.bound.value(&self.points, t, order);
        for (i, end) in self.ends.iter().enumerate() {
            if let (Some((way, speed, slopes)), Some(number)) = (end, self.speeds[i]) {
                let share = pulls.ends[number - self.points.len()] / self.bound.steps as f64;
                for (pull, slope) in pulls.points.iter_mut().zip(slopes) {
                    for (own, slope) in pull.iter_mut().zip([slope.x, slope.y, slope.z]) {
                        *own = *own + *way * (slope * share);
                    }
                }
                pulls.ends[number - self.points.len()] = share * speed;
            }
        }
        // With a direction at the last end only, its number is the first.
        if self.speeds[0].is_none() {
            pulls.ends.swap(0, 1);
        }
        pulls
    }

    /// The parameter at which the curve passes one of its points, and how that changes with each point.
    pub fn place(&self, point: usize) -> (f64, Vec<Vec3>) {
        let mut weights = vec![0.0; self.bound.places.len()];
        weights[point] = 1.0;
        (self.bound.places[point], self.bound.along(&self.points, &weights))
    }
}

/// The equations that the curve obeys: it bends least (`H c + A' l = 0`) and passes its points (`A c = v`).
#[derive(Clone, Debug)]
struct Bound {
    steps: usize,
    /// The parameters of the points, from 0 to 1.
    places: Vec<f64>,
    /// The sum of the roots of all distances, which stands for the parameter 1.
    sum: f64,
    band: Band,
    /// The points that pull the curve, counted from its first point, and the force at each condition.
    net: Vec<Vec3>,
    forces: Vec<Vec3>,
    /// For each point the shares of the net in the derivative by the steps there.
    slopes: Vec<(usize, Shares)>,
}

impl Bound {
    fn new(points: &[Vec3], closed: bool, ends: [Option<Vec3>; 2]) -> Result<Bound, &'static str> {
        let (places, sum) = places(points, closed)?;
        let steps = STEPS * (places.len() - 1);
        let count = if closed { steps } else { steps + DEGREE };
        let mut conditions = Vec::new();
        let mut slopes = Vec::new();
        for (point, place) in points.iter().zip(&places) {
            conditions.push(Condition::new(place * steps as f64, steps, 0, *point - points[0]));
            let slope = Condition::new(place * steps as f64, steps, 1, Vec3::ZERO);
            slopes.push((slope.step, slope.shares));
        }
        for (i, end) in ends.iter().enumerate() {
            if let Some(end) = end {
                conditions.push(Condition::new((i * steps) as f64, steps, 1, *end / steps as f64));
            }
        }

        let mut entries: Vec<(usize, usize, f64)> = Vec::new();
        let mut square = [[0.0; DEGREE + 1]; DEGREE + 1];
        for row in bending(steps) {
            for i in 0..=DEGREE {
                for j in 0..=DEGREE {
                    square[i][j] += row[i] * row[j];
                }
            }
        }
        for step in 0..steps {
            for i in 0..=DEGREE {
                for j in 0..=DEGREE {
                    entries.push(((step + i) % count, (step + j) % count, square[i][j]));
                }
            }
        }
        for (i, condition) in conditions.iter().enumerate() {
            for (j, share) in condition.shares.iter().enumerate() {
                entries.push((count + i, (condition.step + j) % count, *share));
                entries.push(((condition.step + j) % count, count + i, *share));
            }
        }
        // Neighbours on the curve stay neighbours; a closed one is folded, so that its end lies beside its beginning.
        let fold = |place: f64| if closed { 2.0 * place.min(count as f64 - place) } else { place };
        let mut keys: Vec<f64> = (0..count).map(|j| fold(j as f64)).collect();
        keys.extend(conditions.iter().map(|c| fold((c.step as f64 + 2.5) % count as f64)));
        let band =
            Band::new(&keys, &entries).ok_or("the points lie too unevenly for a curve that passes all of them")?;

        let mut right = vec![Vec3::ZERO; keys.len()];
        for (i, condition) in conditions.iter().enumerate() {
            right[count + i] = condition.value;
        }
        let axis = |pick: fn(&Vec3) -> f64| band.solve(right.iter().map(pick).collect());
        let (x, y, z) = (axis(|v| v.x), axis(|v| v.y), axis(|v| v.z));
        let mut net: Vec<Vec3> = (0..keys.len()).map(|i| Vec3::new(x[i], y[i], z[i])).collect();
        let forces = net.split_off(count);
        Ok(Bound { steps, places, sum, band, net, forces, slopes })
    }

    /// A derivative by the parameter, and how it follows the points. `ends` are then the shares of the end conditions, in
    /// their order.
    fn value(&self, points: &[Vec3], t: f64, order: usize) -> (Vec3, Pulls) {
        let count = self.net.len();
        let place = t * self.steps as f64;
        let step = (place.max(0.0) as usize).min(self.steps - 1);
        let scale = (self.steps as f64).powi(order as i32);
        let wanted: Shares = unit_shares(DEGREE, place - step as f64, order);
        let mut right = vec![0.0; count + self.forces.len()];
        for (j, share) in wanted.iter().enumerate() {
            right[(step + j) % count] += share * scale;
        }
        let mut answer = self.band.solve(right);
        let shares = answer.split_off(count);

        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        let mut pulls: Vec<[Vec3; 3]> = (0..points.len()).map(|i| axes.map(|axis| axis * shares[i])).collect();
        // The conditions count from the first point, and the curve is that point plus the net.
        let whole: f64 = shares[..points.len()].iter().sum();
        let own = if order == 0 { 1.0 } else { 0.0 };
        for (pull, axis) in pulls[0].iter_mut().zip(axes) {
            *pull = *pull + axis * (own - whole);
        }
        // When a point moves, the parameters of all points change.
        let loads: Vec<Vec3> = (0..points.len())
            .map(|i| {
                let (first, slope) = &self.slopes[i];
                let along: f64 = (0..=DEGREE).map(|j| slope[j] * answer[(first + j) % count]).sum();
                -(self.forces[i] * along + mixed(&self.net, *first, slope) * shares[i]) * self.steps as f64
            })
            .collect();
        for (axis, load) in axes.iter().zip([|v: &Vec3| v.x, |v: &Vec3| v.y, |v: &Vec3| v.z]) {
            let mut weights: Vec<f64> = loads.iter().map(load).collect();
            weights.resize(self.places.len(), 0.0);
            for (pull, slope) in pulls.iter_mut().zip(self.along(points, &weights)) {
                for (own, slope) in pull.iter_mut().zip([slope.x, slope.y, slope.z]) {
                    *own = *own + *axis * slope;
                }
            }
        }
        let origin = if order == 0 { points[0] } else { Vec3::ZERO };
        let value = origin + mixed(&self.net, step % count, &wanted) * scale;
        let end = |i: usize| shares.get(points.len() + i).copied().unwrap_or(0.0);
        (value, Pulls { points: pulls, ends: [end(0), end(1)] })
    }

    /// How a sum of the places of the points, each with its weight, changes with each point.
    fn along(&self, points: &[Vec3], weights: &[f64]) -> Vec<Vec3> {
        let pieces = self.places.len() - 1;
        let whole: f64 = weights.iter().zip(&self.places).map(|(weight, place)| weight * place).sum();
        let mut slopes = vec![Vec3::ZERO; points.len()];
        let mut behind: f64 = weights[1..].iter().sum();
        for piece in 0..pieces {
            let (a, b) = (piece, (piece + 1) % points.len());
            let way = points[b] - points[a];
            let length = way.length();
            let root = (length + EXTRA / pieces as f64).sqrt();
            let pull = way * ((behind - whole) / (2.0 * root * self.sum * length));
            slopes[b] = slopes[b] + pull;
            slopes[a] = slopes[a] - pull;
            behind -= weights[piece + 1];
        }
        slopes
    }
}

/// A matrix whose numbers lie near its diagonal once its unknowns are sorted, split into two triangles by Gauss'
/// elimination with the largest pivot of each column.
#[derive(Clone, Debug)]
struct Band {
    /// Where each unknown went.
    places: Vec<usize>,
    /// How many rows below the diagonal have numbers.
    reach: usize,
    /// Each row from the column of its own number less `reach`.
    rows: Vec<Vec<f64>>,
    /// The row that each step took to the top, and the factors of the rows below it.
    steps: Vec<(usize, Vec<f64>)>,
}

impl Band {
    /// `keys` tell which unknowns are neighbours. `None` when the equations leave something open.
    fn new(keys: &[f64], entries: &[(usize, usize, f64)]) -> Option<Band> {
        let size = keys.len();
        let mut order: Vec<usize> = (0..size).collect();
        order.sort_by(|&a, &b| keys[a].total_cmp(&keys[b]).then(a.cmp(&b)));
        let mut places = vec![0; size];
        for (place, &unknown) in order.iter().enumerate() {
            places[unknown] = place;
        }
        let reach = entries.iter().map(|&(i, j, _)| places[i].abs_diff(places[j])).max()?;
        // A row that changes its place may bring numbers from twice as far.
        let width = 3 * reach + 1;
        let mut rows = vec![vec![0.0; width]; size];
        for &(i, j, value) in entries {
            rows[places[i]][places[j] + reach - places[i]] += value;
        }
        let mut steps = Vec::with_capacity(size);
        for k in 0..size {
            let below = (k + reach).min(size - 1);
            let at = |row: usize| k + reach - row;
            let (mut top, mut largest) = (k, 0.0f64);
            for row in k..=below {
                let value = rows[row][at(row)].abs();
                if value > largest {
                    (top, largest) = (row, value);
                }
            }
            if !(largest > 0.0 && largest.is_finite()) {
                return None;
            }
            // Row `top` holds the columns from k on farther to the left than row k does.
            let shift = top - k;
            if shift > 0 {
                for column in 0..=2 * reach {
                    let (here, there) = (reach + column, (reach + column).checked_sub(shift));
                    let lower = there.map_or(0.0, |there| rows[top][there]);
                    let upper = rows[k][here];
                    rows[k][here] = lower;
                    if let Some(there) = there {
                        rows[top][there] = upper;
                    }
                }
            }
            let mut factors = Vec::with_capacity(below - k);
            for row in k + 1..=below {
                let (upper, lower) = rows.split_at_mut(row);
                let (upper, lower) = (&upper[k], &mut lower[0]);
                let factor = lower[at(row)] / upper[reach];
                if factor != 0.0 {
                    for column in 0..=2 * reach {
                        let there = at(row) + column;
                        if there < width {
                            lower[there] -= factor * upper[reach + column];
                        }
                    }
                }
                factors.push(factor);
            }
            steps.push((top, factors));
        }
        Some(Band { places, reach, rows, steps })
    }

    fn solve(&self, right: Vec<f64>) -> Vec<f64> {
        let size = right.len();
        let mut values = vec![0.0; size];
        for (unknown, value) in right.into_iter().enumerate() {
            values[self.places[unknown]] = value;
        }
        for (k, (top, factors)) in self.steps.iter().enumerate() {
            values.swap(k, *top);
            let value = values[k];
            for (below, factor) in values[k + 1..].iter_mut().zip(factors) {
                *below -= factor * value;
            }
        }
        for k in (0..size).rev() {
            let row = &self.rows[k];
            let known: f64 =
                (1..=2 * self.reach).filter(|c| k + c < size).map(|c| row[self.reach + c] * values[k + c]).sum();
            values[k] = (values[k] - known) / row[self.reach];
        }
        self.places.iter().map(|&place| values[place]).collect()
    }
}
