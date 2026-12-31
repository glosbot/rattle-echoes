// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves through points whose direction and bend are given at their ends.

use super::fitted::{Condition, DEGREE, STEPS, bending, places, spline};
use super::net::Weighted;
use crate::Spline;
use crate::curve_tools::{exact, rising};
use crate::{Curve, Segment};
use num::{Error, Result, Vec3, solve};

/// What is known at an end of a curve. The default knows nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CurveEnd {
    /// The direction in which the curve runs there, from its first point towards its last one. Its length does not count.
    pub direction: Option<Vec3>,
    /// How it bends there, as the vector to the centre of the bend divided by radius², in 1/mm: it is as long as the
    /// curvature and points to the inside of the bend. Zero for an end that runs straight.
    pub bend: Option<Vec3>,
}

/// A given bend may lean out of the right angle to the direction by so much, in radians: numbers written with seven
/// digits do.
const SQUARE: f64 = 1e-6;
/// The bend that the finished curve has at its ends lies as near as this to the given one, as a part of the larger of
/// it and one over the distance of the points.
const KEPT: f64 = 1e-7;

impl CurveEnd {
    /// The same end of a curve that is walked the other way: the direction turns round, the bend stays.
    pub fn reversed(self) -> CurveEnd {
        CurveEnd { direction: self.direction.map(|way| -way), ..self }
    }

    /// The direction as a unit vector, and the bend square to it. Refused: numbers that are none, a direction without a
    /// length, a bend that does not stand square to the direction.
    pub(crate) fn checked(self) -> Result<CurveEnd> {
        let direction = match self.direction {
            Some(way) => Some(way.unit().ok_or_else(|| Error::refused("an end direction has no length"))?),
            None => None,
        };
        let Some(bend) = self.bend else { return Ok(CurveEnd { direction, bend: None }) };
        if !bend.is_finite() {
            return Err(Error::refused("the bend at an end is infinite or not a number"));
        }
        let Some(way) = direction else { return Ok(CurveEnd { direction, bend: Some(bend) }) };
        let along = bend.dot(way);
        if along.abs() > SQUARE * bend.length() {
            return Err(Error::refused("the bend at an end does not stand square to the direction there"));
        }
        Ok(CurveEnd { direction, bend: Some(bend - way * along) })
    }
}

impl Segment {
    /// How a curve that goes on beyond this piece has to begin so that nobody sees the joint: the direction out of the
    /// piece, and the bend there. With `at_end` false it is the end where the piece begins. For a curve that arrives
    /// here, take it `reversed`.
    pub fn beyond(&self, at_end: bool) -> Result<CurveEnd> {
        let t = if at_end { self.end } else { self.start };
        // Which side of a kink belongs to the piece, and whether its parameter grows on the way out
        let grows = (self.start <= self.end) == at_end;
        let d = rising(&self.curve, t, grows, 2);
        let size = d[1].length();
        let way = d[1].unit().filter(|_| size > 1e-12 && size.is_finite());
        let way = way.ok_or_else(|| Error::refused("a curve stands still at its end and has no direction there"))?;
        let across = d[2] - way * d[2].dot(way);
        let bend = match self.curve {
            Curve::Line { .. } => Vec3::ZERO,
            _ => across / (size * size),
        };
        Ok(CurveEnd { direction: Some(if grows { way } else { -way }), bend: Some(bend) })
    }
}

impl Spline {
    /// The curve of [`Spline::fitted`] through all points, open, that also has a given direction and a given bend at its
    /// ends. It is of degree 5 and smooth up to the fourth derivative, and among all such curves the one that bends least.
    ///
    /// An end with a direction alone is that of `Spline::fitted`. An end with a bend is passed with the speed that the
    /// curve has without any wish; so an end that is given the direction and the bend that it has anyway changes nothing.
    /// A bend without a direction turns the direction only as far as needed to stand square to it.
    ///
    /// The distances are millimetres, as in `Spline::fitted`. Refused: what that function refuses, a direction without a
    /// length, and a bend that does not stand square to its direction.
    pub fn fitted_with(points: &[Vec3], ends: [CurveEnd; 2]) -> Result<Spline> {
        let mut ends = [ends[0].checked()?, ends[1].checked()?];
        let alone = ends.map(|end| end.direction.filter(|_| end.bend.is_none()));
        let base = Spline::fitted(points, false, alone).map_err(Error::refused)?;
        if ends.iter().all(|end| end.bend.is_none()) {
            return Ok(base);
        }
        let free = Spline::fitted(points, false, [None, None]).map_err(Error::refused)?;
        let mut speeds = [0.0; 2];
        for (i, end) in ends.iter_mut().enumerate() {
            let Some(bend) = end.bend else { continue };
            let own = free.derivatives(i as f64)[1];
            speeds[i] = own.length();
            if end.direction.is_none() {
                let square = bend.unit().map_or(own, |side| own - side * own.dot(side));
                let way = square.unit().filter(|_| square.length() > SQUARE * speeds[i]);
                end.direction = Some(
                    way.ok_or_else(|| Error::refused("the curve runs along the bend that it is given at its end"))?,
                );
            }
        }
        let change = added(points, &base, ends, speeds)?;
        let mut result = base;
        for (point, more) in result.points.iter_mut().zip(&change.points) {
            *point = *point + *more;
        }
        let far = (points[points.len() - 1] - points[0]).length().max((points[1] - points[0]).length());
        for (i, end) in ends.iter().enumerate() {
            let (Some(bend), Some(way)) = (end.bend, end.direction) else { continue };
            let (start, stop) = result.domain();
            let whole = Segment { curve: Curve::Spline(result.clone().into()), start, end: stop };
            let there = whole.beyond(i == 1)?;
            let sign = if i == 1 { 1.0 } else { -1.0 };
            let is_kept = there.direction.is_some_and(|own| (own * sign - way).length() <= KEPT)
                && there.bend.is_some_and(|own| (own - bend).length() <= KEPT * bend.length().max(1.0 / far));
            if !is_kept {
                return Err(Error::refused("the points lie too unevenly for a curve with this bend at its end"));
            }
        }
        Ok(result)
    }
}

/// What has to be added to a curve through points so that its ends bend as given. It is 0 in all points.
///
/// The curve `base` bends least under its own conditions. So what is added to it only has to bend least itself, and it is a
/// sum of four curves: with the first or the second derivative 1 at one end and all other conditions 0. How much the curve
/// speeds up along its direction at an end is open; it follows from the least bending.
fn added(points: &[Vec3], base: &Spline, ends: [CurveEnd; 2], speeds: [f64; 2]) -> Result<Spline> {
    let uneven = || Error::refused("the points lie too unevenly for a curve with this bend at its end");
    let (places, _) = places(points, false).map_err(Error::refused)?;
    let steps = STEPS * (places.len() - 1);
    let count = steps + DEGREE;
    // The value of each condition in the four curves, which stand in the three coordinates and the weight
    let one = |k: usize| {
        let at = |i: usize| if i == k { 1.0 } else { 0.0 };
        Weighted { p: Vec3::new(at(0), at(1), at(2)), w: at(3) }
    };
    let mut wanted: Vec<(Condition, Weighted)> = Vec::new();
    for place in &places {
        wanted.push((Condition::new(place * steps as f64, steps, 0, Vec3::ZERO), Weighted::ZERO));
    }
    for (i, end) in ends.iter().enumerate() {
        for order in [1, 2] {
            if end.bend.is_some() || (order == 1 && end.direction.is_some()) {
                let value = if end.bend.is_some() { one(2 * i + order - 1) } else { Weighted::ZERO };
                wanted.push((Condition::new((i * steps) as f64, steps, order, Vec3::ZERO), value));
            }
        }
    }
    wanted.sort_by_key(|(condition, _)| condition.step);

    // The unknowns are the points and one force for each condition, which comes behind the points it has to do with
    let mut numbers = vec![0; count];
    let mut forces = vec![0; wanted.len()];
    let mut next = 0;
    for (point, number) in numbers.iter_mut().enumerate() {
        *number = next;
        next += 1;
        for (force, (condition, _)) in forces.iter_mut().zip(&wanted) {
            if condition.step + DEGREE == point {
                *force = next;
                next += 1;
            }
        }
    }
    let bending = bending(steps);
    let mut rows: Vec<Vec<f64>> = vec![vec![0.0; 2 * DEGREE + 1]; count];
    for step in 0..steps {
        for row in &bending {
            for i in 0..=DEGREE {
                for j in 0..=DEGREE {
                    rows[step + i][DEGREE + j - i] += row[i] * row[j];
                }
            }
        }
    }
    let mut equations: Vec<Vec<(usize, f64)>> = Vec::with_capacity(next);
    let mut right = Vec::with_capacity(next);
    for (i, row) in rows.iter().enumerate() {
        let mut equation: Vec<(usize, f64)> = Vec::new();
        for (j, value) in row.iter().enumerate().filter(|(j, _)| (DEGREE..count + DEGREE).contains(&(i + j))) {
            equation.push((numbers[i + j - DEGREE], *value));
        }
        for (force, (condition, _)) in forces.iter().zip(&wanted) {
            if (condition.step..=condition.step + DEGREE).contains(&i) {
                equation.push((*force, condition.shares[i - condition.step]));
            }
        }
        equations.push(equation);
        right.push(Weighted::ZERO);
    }
    for (condition, value) in &wanted {
        equations.push((0..=DEGREE).map(|j| (numbers[condition.step + j], condition.shares[j])).collect());
        right.push(*value);
    }
    let mut found = exact(next, &equations, &right).ok_or_else(uneven)?;
    // A second round takes away what rounding left
    let known = |sum: Weighted, share: &(usize, f64)| sum.add(found[share.0], -share.1);
    let missing: Vec<Weighted> =
        equations.iter().zip(&right).map(|(row, value)| row.iter().fold(*value, known)).collect();
    let more = exact(next, &equations, &missing).ok_or_else(uneven)?;
    found.iter_mut().zip(more).for_each(|(own, more)| *own = own.add(more, 1.0));
    let four = |q: &Weighted| [q.p.x, q.p.y, q.p.z, q.w];
    let curves: Vec<[f64; 4]> = numbers.iter().map(|&number| four(&found[number])).collect();

    // How much two of the four curves bend together
    let mut together = [[0.0; 4]; 4];
    for step in 0..steps {
        for row in &bending {
            let mut sums = [0.0; 4];
            for (j, share) in row.iter().enumerate() {
                for (sum, value) in sums.iter_mut().zip(curves[step + j]) {
                    *sum += share * value;
                }
            }
            for a in 0..4 {
                for b in 0..4 {
                    together[a][b] += sums[a] * sums[b];
                }
            }
        }
    }

    // What the base lacks in each condition, counted in steps, and then the best change of the speed
    let mut values = [Vec3::ZERO; 4];
    let mut ways = [Vec3::ZERO; 2];
    for (i, end) in ends.iter().enumerate() {
        if let (Some(bend), Some(way)) = (end.bend, end.direction) {
            let own = base.derivatives(i as f64);
            let size = steps as f64;
            ways[i] = way;
            values[2 * i] = (way * speeds[i] - own[1]) / size;
            values[2 * i + 1] = (bend * (speeds[i] * speeds[i]) - own[2]) / (size * size);
        }
    }
    let pull = |k: usize| (0..4).fold(Vec3::ZERO, |sum, b| sum + values[b] * together[k][b]);
    let bends = ends.map(|end| end.bend.is_some());
    let cross = if bends[0] && bends[1] { together[1][3] * ways[0].dot(ways[1]) } else { 0.0 };
    let own = |i: usize| if bends[i] { together[2 * i + 1][2 * i + 1] } else { 1.0 };
    let rest = |i: usize| if bends[i] { -pull(2 * i + 1).dot(ways[i]) } else { 0.0 };
    let faster = solve([[own(0), cross], [cross, own(1)]], [rest(0), rest(1)]).ok_or_else(uneven)?;
    for i in 0..2 {
        values[2 * i + 1] = values[2 * i + 1] + ways[i] * faster[i];
    }
    let net: Vec<Vec3> = curves.iter().map(|own| (0..4).fold(Vec3::ZERO, |sum, k| sum + values[k] * own[k])).collect();
    let nowhere = vec![Vec3::ZERO; points.len()];
    Ok(spline(net, &nowhere, false))
}
