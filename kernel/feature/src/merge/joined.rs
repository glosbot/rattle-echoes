// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pieces of one spline surface, put together again without any distance.

use crate::checks::is_same;
use geom::{SplineSurface, Surface};
use num::Vec3;

/// Points of two nets that lie this near, in millimetres, are the same.
const SAME: f64 = 1e-9;
/// So many pairs of pieces are tried at most.
const TRIES: usize = 2000;

/// The one surface out of which these were cut, when all of them are splines that go on into each other along whole sides
/// with the same places and the same speed.
pub(super) fn joined(surfaces: &[&Surface]) -> Option<SplineSurface> {
    let mut waiting: Vec<&SplineSurface> = Vec::new();
    for surface in surfaces {
        let Surface::Spline(spline) = surface else { return None };
        if !waiting.iter().any(|other| is_same(*other, &**spline)) {
            waiting.push(spline);
        }
    }
    let mut left = TRIES;
    together(waiting.into_iter().cloned().collect(), &mut left)
}

/// All pieces as one. Any two that share a whole side become one: of four quarters first two halves. A pair that leads
/// nowhere is given up for another one, as long as tries are `left`.
fn together(pieces: Vec<SplineSurface>, left: &mut usize) -> Option<SplineSurface> {
    if pieces.len() < 2 {
        return pieces.into_iter().next();
    }
    for i in 0..pieces.len() {
        for k in i + 1..pieces.len() {
            *left = left.checked_sub(1)?;
            let Some(both) = along_any(&pieces[i], &pieces[k]) else { continue };
            let mut rest = pieces.clone();
            rest.swap_remove(k);
            rest[i] = both;
            if let Some(whole) = together(rest, left) {
                return Some(whole);
            }
        }
    }
    None
}

/// Two pieces that meet along any of their sides, as one in the directions of the first.
fn along_any(one: &SplineSurface, two: &SplineSurface) -> Option<SplineSurface> {
    let ways = [two.clone(), two.reversed_u(), two.reversed_v(), two.reversed_u().reversed_v()];
    let ways: Vec<SplineSurface> = ways.iter().flat_map(|way| [way.clone(), way.swapped()]).collect();
    ways.iter().find_map(|two| {
        let along_u = after(one, two).or_else(|| after(two, one));
        along_u.or_else(|| {
            let (one, two) = (one.swapped(), two.swapped());
            after(&one, &two).or_else(|| after(&two, &one)).map(|both| both.swapped())
        })
    })
}

/// The second behind the end of u of the first.
fn after(one: &SplineSurface, two: &SplineSurface) -> Option<SplineSurface> {
    let alike_weights = one.weights.is_empty() == two.weights.is_empty();
    let count = one.count_v();
    let degree = one.degree_u;
    let alike = degree == two.degree_u && one.degree_v == two.degree_v && count == two.count_v();
    if !alike_weights || !alike || !same_knots(&one.knots_v, &two.knots_v) {
        return None;
    }
    // With weights a net is one of places times their weight, and of the weights themselves
    let weight = |surface: &SplineSurface, i: usize| surface.weights.get(i).copied().unwrap_or(1.0);
    let row = |surface: &SplineSurface, i: usize| -> Vec<(Vec3, f64)> {
        (i * count..(i + 1) * count).map(|k| (surface.points[k] * weight(surface, k), weight(surface, k))).collect()
    };
    let last = one.count_u() - 1;
    // A weight counts as much as the place that it moves
    let size = one.points.iter().fold(1.0, |size: f64, p| size.max(p.length()));
    let near = |a: (Vec3, f64), b: (Vec3, f64)| (a.0 - b.0).length() <= SAME && (a.1 - b.1).abs() * size <= SAME;
    if !row(one, last).iter().zip(row(two, 0)).all(|(a, b)| near(*a, b)) {
        return None;
    }
    // The speed at the seam, from the last and the first points of the net
    let end = one.domain_u().1;
    let shift = end - two.domain_u().0;
    let before = end - one.knots_u[one.knots_u.len() - degree - 2];
    let behind = two.knots_u[degree + 1] - two.domain_u().0;
    let smooth = (0..count).all(|j| {
        let speed = |to: (Vec3, f64), from: (Vec3, f64), long: f64| {
            let part = before.min(behind) / long;
            ((to.0 - from.0) * part, (to.1 - from.1) * part)
        };
        near(speed(row(one, last)[j], row(one, last - 1)[j], before), speed(row(two, 1)[j], row(two, 0)[j], behind))
    });
    if !smooth {
        return None;
    }
    let mut knots_u = one.knots_u[..one.knots_u.len() - 1].to_vec();
    knots_u.extend(two.knots_u[degree + 1..].iter().map(|knot| knot + shift));
    let points = [&one.points[..], &two.points[count..]].concat();
    let weights = [&one.weights[..], two.weights.get(count..).unwrap_or(&[])].concat();
    Some(SplineSurface { knots_u, points, weights, ..one.clone() })
}

fn same_knots(one: &[f64], two: &[f64]) -> bool {
    one.len() == two.len() && one.iter().zip(two).all(|(a, b)| (a - b).abs() <= 1e-12 * (1.0 + a.abs()))
}
