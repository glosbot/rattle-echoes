// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The curve that a sketch lays through points, with the shape that Fusion 360 gives it.

use super::basis::shares;
use crate::Spline;
use num::Vec3;

/// The degree of the curve, and the even steps between two of its points.
pub(super) const DEGREE: usize = 5;
pub(super) const STEPS: usize = 5;
/// The parameter grows from point to point with the root of their distance, after this length in millimetres, shared by
/// all pieces, was added to it.
pub(super) const EXTRA: f64 = 2.2;
/// What the curve keeps low: the integrals of the squares of its first, second and third derivative by the parameter,
/// with these weights. So it is short, bends little and changes its bending little.
const WEIGHTS: [f64; 3] = [25.6, 1.0, 0.2048];
/// How much faster the curve runs at an end with a direction than it would without one.
pub(super) const FASTER: f64 = 1.0308;

/// How much more a point of the curve counts than its bending while the equations are solved. The rounds after the first
/// one take away what this leaves.
const HEAVY: f64 = 1e6;
const ROUNDS: usize = 4;
/// The curve has to pass its points as near as this, in millimetres.
const CLOSE: f64 = 1e-7;

impl Spline {
    /// The curve through all points that bends least, as Fusion 360 lays it through the points of a sketch: of degree 5,
    /// with five even steps between two points, and smooth up to the fourth derivative. A closed one goes back to the
    /// first point, which is not repeated, and is equally smooth there. The parameter runs from 0 to 1.
    ///
    /// The distances are millimetres, and they have to be: the curve through points twice as far apart is not twice as
    /// large.
    ///
    /// `ends` are the directions in which an open curve leaves its first point and reaches its last one.
    ///
    /// Where the rule comes from: curves in STEP files that Fusion wrote, an open one through 65 points and closed ones
    /// through 72 and 32. The largest distance from them is 2.4e-11 mm. One curve through 4 points is known from a mesh
    /// that Fusion wrote, to 0.001 mm; its last end has a direction, and there it runs 1.0308 times as fast as it would
    /// without one. No reason for that number is known.
    ///
    /// Assumed: that fewer than 32 points and points that do not lie in a plane follow the same rule, and that every end
    /// with a direction is faster by the same factor.
    ///
    /// Refused: neighbours that lie on one another, a closed curve with a direction or with fewer than three points, and
    /// points at such uneven distances that no curve of this kind passes all of them.
    pub fn fitted(points: &[Vec3], closed: bool, ends: [Option<Vec3>; 2]) -> Result<Spline, &'static str> {
        if !(points.iter().all(|p| p.is_finite()) && ends.iter().flatten().all(|way| way.is_finite())) {
            return Err("a point or an end direction is infinite or not a number");
        }
        if ends == [None, None] {
            return least(points, closed, [None, None]);
        }
        if closed {
            return Err("a closed curve has no ends with a direction");
        }
        let free = least(points, false, [None, None])?;
        let mut speeds = [None, None];
        for (i, end) in ends.iter().enumerate() {
            if let Some(end) = end {
                let way = end.unit().ok_or("an end direction has no length")?;
                speeds[i] = Some(way * (free.derivatives(i as f64)[1].length() * FASTER));
            }
        }
        least(points, false, speeds)
    }
}

/// The curve with the least bending through the points. `ends` are its derivatives at 0 and 1.
fn least(points: &[Vec3], closed: bool, ends: [Option<Vec3>; 2]) -> Result<Spline, &'static str> {
    let (places, _) = places(points, closed)?;
    let steps = STEPS * (places.len() - 1);
    // All numbers count from the first point, so that a sketch far away from its origin loses nothing.
    let mut wanted: Vec<Condition> = Vec::with_capacity(points.len() + 2);
    for (point, place) in points.iter().zip(&places) {
        wanted.push(Condition::new(place * steps as f64, steps, 0, *point - points[0]));
    }
    for (i, end) in ends.iter().enumerate() {
        if let Some(end) = end {
            wanted.push(Condition::new((i * steps) as f64, steps, 1, *end / steps as f64));
        }
    }
    wanted.sort_by_key(|condition| condition.step);

    let bending = bending(steps);
    let mut net = vec![Vec3::ZERO; if closed { steps } else { steps + DEGREE }];
    let mut pulls = vec![Vec3::ZERO; wanted.len()];
    for _ in 0..ROUNDS {
        let mut system = Triangle::new(net.len(), closed);
        let mut next = 0;
        for step in 0..steps {
            while let Some(condition) = wanted.get(next).filter(|condition| condition.step == step) {
                let value = condition.miss(&net) + pulls[next];
                system.add(step, condition.shares.map(|share| share * HEAVY), value * HEAVY);
                next += 1;
            }
            for row in &bending {
                system.add(step, *row, -mixed(&net, step, row));
            }
        }
        for (point, change) in net.iter_mut().zip(system.solve()) {
            *point = *point + change;
        }
        for (pull, condition) in pulls.iter_mut().zip(&wanted) {
            *pull = *pull + condition.miss(&net);
        }
    }
    // Written so that numbers that are not finite count as a miss.
    if !wanted.iter().all(|condition| condition.miss(&net).length() < CLOSE) {
        return Err("the points lie too unevenly for a curve that passes all of them");
    }

    Ok(spline(net, points, closed))
}

/// The curve from the points that pull it, which count from the first point that it passes.
pub(super) fn spline(mut net: Vec<Vec3>, points: &[Vec3], closed: bool) -> Spline {
    let steps = if closed { net.len() } else { net.len() - DEGREE };
    net.extend_from_within(..if closed { DEGREE } else { 0 });
    let knot = |i: usize| (i as f64 - DEGREE as f64) / steps as f64;
    let even = Spline {
        degree: DEGREE,
        knots: (0..=steps + 2 * DEGREE).map(knot).collect(),
        points: net.into_iter().map(|point| points[0] + point).collect(),
        weights: Vec::new(),
    };
    let mut curve = even.piece(0.0, 1.0);
    let last = curve.points.len() - 1;
    curve.points[0] = points[0];
    curve.points[last] = points[if closed { 0 } else { points.len() - 1 }];
    curve
}

/// The parameters of the points, from 0 to 1; those of a closed curve end with the first point again. And the number that
/// they were divided by.
pub(super) fn places(points: &[Vec3], closed: bool) -> Result<(Vec<f64>, f64), &'static str> {
    if points.len() < if closed { 3 } else { 2 } {
        return Err("too few points for a curve");
    }
    let pieces = if closed { points.len() } else { points.len() - 1 };
    let mut places = vec![0.0];
    let mut sum = 0.0;
    for i in 0..pieces {
        let length = (points[(i + 1) % points.len()] - points[i]).length();
        if length.is_nan() || length <= 1e-9 {
            return Err("two points of a curve lie on one another");
        }
        sum += (length + EXTRA / pieces as f64).sqrt();
        places.push(sum);
    }
    Ok((places.into_iter().map(|place| place / sum).collect(), sum))
}

/// How much each of the points that count on one step has to do with a value there.
pub(super) type Shares = [f64; DEGREE + 1];

/// A value that the curve must have at a place.
pub(super) struct Condition {
    pub step: usize,
    pub shares: Shares,
    pub value: Vec3,
}

impl Condition {
    /// The derivative of the order 0 or 1 at a place, which counts in steps.
    pub fn new(place: f64, steps: usize, order: usize, value: Vec3) -> Condition {
        let step = (place as usize).min(steps - 1);
        Condition { step, shares: unit_shares(DEGREE, place - step as f64, order), value }
    }

    /// What the curve lacks there.
    fn miss(&self, net: &[Vec3]) -> Vec3 {
        self.value - mixed(net, self.step, &self.shares)
    }
}

/// The sum of the points of a step with their shares. Behind the last point of a closed curve the first one follows.
pub(super) fn mixed(net: &[Vec3], step: usize, shares: &Shares) -> Vec3 {
    let mut sum = Vec3::ZERO;
    for (j, share) in shares.iter().enumerate() {
        sum = sum + net[(step + j) % net.len()] * *share;
    }
    sum
}

/// The shares of the points between knots at even distances of 1, `x` behind the beginning of a step.
pub(super) fn unit_shares<const N: usize>(degree: usize, x: f64, order: usize) -> [f64; N] {
    let knots: Vec<f64> = (0..=2 * degree + 1).map(|i| i as f64 - degree as f64).collect();
    let row = shares::<4>(&knots, degree, degree, x)[order];
    std::array::from_fn(|j| row[j])
}

/// The rows whose squares add up to what one step adds to the integrals. Their largest number is 1.
pub(super) fn bending(steps: usize) -> Vec<Shares> {
    // Gauss' five places and weights, which are exact up to the degree 9.
    let (near, far) = ((5.0 - (40.0f64 / 7.0).sqrt()).sqrt() / 3.0, (5.0 + (40.0f64 / 7.0).sqrt()).sqrt() / 3.0);
    let (more, less) = ((322.0 + 13.0 * 70.0f64.sqrt()) / 1800.0, (322.0 - 13.0 * 70.0f64.sqrt()) / 1800.0);
    let mut rows = Vec::with_capacity(15);
    for (place, weight) in [(-far, less), (-near, more), (0.0, 64.0 / 225.0), (near, more), (far, less)] {
        let x = (1.0 + place) / 2.0;
        // Each derivative by the parameter is `steps` times the one by the step.
        let size = |order: i32| (weight * WEIGHTS[order as usize - 1]).sqrt() * (steps as f64).powi(order - 2);
        rows.push(differences(&unit_shares::<5>(4, x, 0), &[-1.0, 1.0], size(1)));
        rows.push(differences(&unit_shares::<4>(3, x, 0), &[1.0, -2.0, 1.0], size(2)));
        rows.push(differences(&unit_shares::<3>(2, x, 0), &[-1.0, 3.0, -3.0, 1.0], size(3)));
    }
    let largest = rows.iter().flatten().fold(0.0f64, |largest, value| largest.max(value.abs()));
    rows.iter().map(|row| row.map(|value| value / largest)).collect()
}

/// A derivative of a spline is a spline of a lower degree, whose points are differences of the points. This gives its
/// shares back to the points themselves.
fn differences(shares: &[f64], signs: &[f64], size: f64) -> Shares {
    let mut row = [0.0; DEGREE + 1];
    for (i, share) in shares.iter().enumerate() {
        for (j, sign) in signs.iter().enumerate() {
            row[i + j] += share * sign * size;
        }
    }
    row
}

/// An equation between neighbours: the first unknown, the shares from there on, the shares of the last unknowns when the
/// curve is closed, and the value.
#[derive(Clone, Copy)]
struct Row {
    first: usize,
    near: Shares,
    last: [f64; DEGREE],
    value: Vec3,
}

/// The unknown points, bound by more equations than there are points. Rotations bring each new equation to a triangle, so
/// the squares of what the equations miss stay as they are.
struct Triangle {
    rows: Vec<Option<Row>>,
    /// The last points of a closed curve, which its beginning also needs.
    corner: [Row; DEGREE],
    closed: bool,
}

impl Triangle {
    fn new(count: usize, closed: bool) -> Triangle {
        let empty = Row { first: 0, near: [0.0; DEGREE + 1], last: [0.0; DEGREE], value: Vec3::ZERO };
        let rows = vec![None; if closed { count - DEGREE } else { count }];
        Triangle { rows, corner: [empty; DEGREE], closed }
    }

    /// Adds the equation that a step of the curve has with its points. The steps must come in order.
    fn add(&mut self, step: usize, shares: Shares, value: Vec3) {
        let count = self.rows.len();
        let mut row = Row { first: step, near: [0.0; DEGREE + 1], last: [0.0; DEGREE], value };
        if step >= count {
            row.first = 0;
        }
        for (j, share) in shares.into_iter().enumerate() {
            let point = (step + j) % if self.closed { count + DEGREE } else { usize::MAX };
            if point >= count {
                row.last[point - count] = share;
            } else {
                row.near[point - row.first] = share;
            }
        }
        while row.first < count && row.near != [0.0; DEGREE + 1] {
            if row.near[0] != 0.0 {
                match &mut self.rows[row.first] {
                    Some(top) => {
                        let (c, s) = turn(top.near[0], row.near[0]);
                        for (a, b) in
                            top.near.iter_mut().zip(&mut row.near).chain(top.last.iter_mut().zip(&mut row.last))
                        {
                            (*a, *b) = (c * *a + s * *b, c * *b - s * *a);
                        }
                        (top.value, row.value) = (top.value * c + row.value * s, row.value * c - top.value * s);
                    }
                    free => {
                        *free = Some(row);
                        return;
                    }
                }
            }
            row.near.rotate_left(1);
            row.near[DEGREE] = 0.0;
            row.first += 1;
        }
        for (i, top) in self.corner.iter_mut().enumerate() {
            if row.last[i] == 0.0 {
                continue;
            }
            let (c, s) = turn(top.last[i], row.last[i]);
            for (a, b) in top.last.iter_mut().zip(&mut row.last) {
                (*a, *b) = (c * *a + s * *b, c * *b - s * *a);
            }
            (top.value, row.value) = (top.value * c + row.value * s, row.value * c - top.value * s);
        }
    }

    /// The points. Not finite where the equations leave one open.
    fn solve(&self) -> Vec<Vec3> {
        let count = self.rows.len();
        let mut last = [Vec3::ZERO; DEGREE];
        if self.closed {
            for i in (0..DEGREE).rev() {
                let row = &self.corner[i];
                let known = (i + 1..DEGREE).fold(row.value, |sum, j| sum - last[j] * row.last[j]);
                last[i] = known / row.last[i];
            }
        }
        let mut points = vec![Vec3::new(f64::NAN, f64::NAN, f64::NAN); count];
        for i in (0..count).rev() {
            let Some(row) = &self.rows[i] else { continue };
            let mut known = row.value;
            for (j, share) in row.near.iter().enumerate().skip(1).filter(|(j, _)| i + j < count) {
                known = known - points[i + j] * *share;
            }
            for (point, share) in last.iter().zip(&row.last) {
                known = known - *point * *share;
            }
            points[i] = known / row.near[0];
        }
        if self.closed {
            points.extend(last);
        }
        points
    }
}

/// The turn that brings the second number to 0.
fn turn(a: f64, b: f64) -> (f64, f64) {
    let length = a.hypot(b);
    (a / length, b / length)
}
