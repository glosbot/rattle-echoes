// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Directions along an outline in the terms of its curve: the ways of a loft at an end, as control points that belong
//! to those of the outline. Where the curve has too few of them to follow the directions, all sections get more knots.

use super::curves::FOLLOW;
use super::ends::Ends;
use super::matching::{Stop, Track};
use geom::Spline;
use num::{Error, Result, Vec3};

/// More pieces than this along one face mean that the directions do not settle.
const MOST: usize = 2048;
/// Second derivatives act on the skin with a much smaller part than first ones.
const BENDS: f64 = 100.0;

/// The ways and the bends at the control points of a section.
pub(super) struct Field {
    pub section: usize,
    pub ways: Vec<Vec3>,
    pub bends: Vec<Vec3>,
}

/// The fields of all ends that have some. `curves` are those of a run in all sections, `ends` the places between 0 and
/// 1 where its strips begin and end.
pub(super) fn fields(
    curves: &mut [Option<Spline>],
    track: &Track,
    run: &[usize],
    ends: &[f64],
    conditions: &Ends,
) -> Result<Vec<Field>> {
    let mut degree = 1;
    loop {
        let mut result = Vec::new();
        for (section, bends) in conditions.fields() {
            let Some(curve) = &curves[section] else {
                return Err(Error::refused("a side of the skin that is a point at its end has no direction there"));
            };
            let way = |u: f64| {
                let k = ends[1..run.len()].partition_point(|&end| end <= u);
                // At the end of a strip its own direction counts, and both are the same
                let share = share(track, section, run[k], curve.point(u), (u - ends[k]) / (ends[k + 1] - ends[k]));
                conditions.way(section, track, run[k], share)
            };
            let Some(field) = field(curve, section, bends, &way) else { break };
            result.push(field);
        }
        if result.len() == conditions.fields().len() {
            return Ok(result);
        }
        degree = 3.max(degree);
        for curve in curves.iter_mut().flatten() {
            if curve.degree < degree {
                *curve = curve.raised(degree);
                continue;
            }
            let places = places(&curve.knots);
            if places.len() > MOST {
                return Err(Error::refused(format!("the directions at an end cannot be followed within {FOLLOW} mm")));
            }
            for pair in places.windows(2) {
                *curve = curve.with_knot((pair[0] + pair[1]) / 2.0, 1);
            }
        }
    }
}

/// How far along a strip a point of it lies, by length. `near` is about that place.
fn share(track: &Track, section: usize, strip: usize, point: Vec3, near: f64) -> f64 {
    let Stop::Ring(ring) = &track.stops[section] else { return near };
    if near <= 0.0 || near >= 1.0 {
        return near.clamp(0.0, 1.0);
    }
    let (from, to) = track.strips[strip].ends[section];
    let mut off = ring.nearest(point).0 - from;
    if ring.closed {
        off = off.rem_euclid(ring.length);
    }
    let share = off / (to - from);
    // Just before the start it was found at the end of the whole outline
    if (share - near).abs() > 0.5 { near } else { share.clamp(0.0, 1.0) }
}

/// The places of the knots without repeats.
pub(super) fn places(knots: &[f64]) -> Vec<f64> {
    let mut places = knots.to_vec();
    places.dedup();
    places
}

/// None when the curve has too few control points for the ways.
fn field(curve: &Spline, section: usize, bends: bool, way: &dyn Fn(f64) -> (Vec3, Vec3)) -> Option<Field> {
    let (degree, count) = (curve.degree, curve.points.len());
    let means: Vec<f64> =
        (0..count).map(|i| curve.knots[i + 1..=i + degree].iter().sum::<f64>() / degree as f64).collect();
    let mut rows: Vec<Vec<f64>> = means.iter().map(|&u| shares(curve, u)).collect();
    let asked: Vec<(Vec3, Vec3)> = means.iter().map(|&u| way(u)).collect();
    let mut sides = [asked.iter().map(|way| way.0).collect::<Vec<Vec3>>(), asked.iter().map(|way| way.1).collect()];
    // Every row has at most degree + 1 numbers around the diagonal, and no step needs another order
    for i in 0..count {
        let reach = (i + degree + 1).min(count);
        let middle = rows[i][i];
        if middle.abs() < 1e-300 {
            return None;
        }
        for k in i + 1..reach {
            let factor = rows[k][i] / middle;
            if factor != 0.0 {
                for j in i..reach {
                    rows[k][j] -= factor * rows[i][j];
                }
                for side in &mut sides {
                    side[k] = side[k] - side[i] * factor;
                }
            }
        }
    }
    for side in &mut sides {
        for i in (0..count).rev() {
            let mut sum = side[i];
            for j in i + 1..(i + degree + 1).min(count) {
                sum = sum - side[j] * rows[i][j];
            }
            side[i] = sum / rows[i][i];
        }
    }
    let [ways, own] = sides;
    let at = |points: &[Vec3], shares: &[f64]| {
        points.iter().zip(shares).fold(Vec3::ZERO, |sum, (point, share)| sum + *point * *share)
    };
    for pair in places(&curve.knots).windows(2) {
        for part in 1..8 {
            let u = pair[0] + (pair[1] - pair[0]) * f64::from(part) / 8.0;
            let shares = shares(curve, u);
            let (one, two) = way(u);
            if (at(&ways, &shares) - one).length() > FOLLOW
                || bends && (at(&own, &shares) - two).length() > BENDS * FOLLOW
            {
                return None;
            }
        }
    }
    Some(Field { section, ways, bends: own })
}

/// How much each control point of a curve counts at a place.
fn shares(curve: &Spline, u: f64) -> Vec<f64> {
    let (degree, knots, count) = (curve.degree, &curve.knots, curve.points.len());
    let span = knots.partition_point(|&knot| knot <= u).clamp(degree + 1, count) - 1;
    // From degree to degree each one is spread over two
    let mut own = vec![1.0];
    for d in 1..=degree {
        let mut next = vec![0.0; d + 1];
        for (k, share) in own.iter().enumerate() {
            let (low, high) = (knots[span + 1 + k - d], knots[span + 1 + k]);
            let part = if high > low { (u - low) / (high - low) } else { 0.0 };
            next[k] += share * (1.0 - part);
            next[k + 1] += share * part;
        }
        own = next;
    }
    let mut result = vec![0.0; count];
    for (k, share) in own.into_iter().enumerate() {
        let i = span - degree + k;
        result[i] = share * curve.weights.get(i).copied().unwrap_or(1.0);
    }
    let sum: f64 = result.iter().sum();
    result.iter().map(|share| share / sum).collect()
}
