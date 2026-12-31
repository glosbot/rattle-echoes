// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The largest distance between two things: found between the corners of the facets by branch and bound, then taken to
//! the exact surfaces and edges.

mod far_points;
mod far_side;

use super::apart::{Thing, back};
use super::check::corners;
use super::{Gap, SAME};
use far_points::Points;
use far_side::Side;
use num::{Error, Matrix, Result, Vec3};

/// Above this many corners one stands for its neighbours, as a start of the way to the exact places.
const THINNED: usize = 4000;
/// Exact places can lie this much farther apart than the corners of the facets that are farthest apart, in mm: the
/// facets of each lie up to 0.002 mm beside its surfaces, and as much again for corners that a cut left on a chord.
const MARGIN: f64 = 0.008;
/// So many pairs of corners, as far from each other as they lie, the way to the exact places begins at, at the most.
const STARTS: usize = 12;
/// So many turns from one end to the other before the search stops with what it has; it mostly takes fewer than ten.
const STEPS: usize = 200;
/// A turn that makes the distance longer by less than this, in mm, was the last one.
const LITTLE: f64 = 1e-11;
/// The corners of an edge lie this close to it, in mm.
const FACETS: f64 = 0.002;

/// The largest distance between two things, and the places at its ends, in the coordinates of the first one; `place`
/// takes the coordinates of the second one there. With the same thing twice and `Matrix::IDENTITY` this is its
/// diameter.
///
/// A solid counts with its surface: no point inside is farther than one on the surface. The places lie on the exact
/// surfaces and edges, and at the places found no small step along them makes the distance longer. The search starts at
/// the corners of the facets that are farthest apart, at up to twelve pairs of them that are within 0.008 mm of the
/// largest, as far from each other as they lie: with still more such places that differ, the answer can be too short by
/// as much. Lines, circles, spheres and tori are followed exactly; splines and ellipses to about 1e-9 mm.
///
/// Refused for an axis, which has no end, and when `place` does more than to move and turn. An `Argument` for a
/// coordinate that is not a finite number.
pub fn farthest(one: &Thing, two: &Thing, place: &Matrix) -> Result<Gap> {
    if place.even_scale() != Some(1.0) || !place.origin.is_finite() {
        return Err(Error::refused("a distance is measured only between things that keep their size"));
    }
    let sides = [Side::new(one, Matrix::IDENTITY, Matrix::IDENTITY), Side::new(two, *place, back(place))];
    let sets = [Points::new(corner_points(one, &Matrix::IDENTITY)?), Points::new(corner_points(two, place)?)];
    let pairs = candidates(&sets);
    let mut best = Gap { distance: -1.0, points: [Vec3::ZERO; 2] };
    for start in spread(&pairs) {
        let found = climb(&sides, start)?;
        if found.distance > best.distance {
            best = found;
        }
    }
    if best.distance <= SAME {
        best = Gap { distance: 0.0, points: [best.points[0]; 2] };
    }
    Ok(best)
}

/// The corners of a thing where `place` puts it, each once.
fn corner_points(thing: &Thing, place: &Matrix) -> Result<Vec<Vec3>> {
    let none = || Error::argument("an edge or a point has a coordinate that is not a finite number");
    let points: Vec<Vec3> = match thing {
        Thing::Body { mesh, .. } => used(mesh, 0..mesh.triangles.len()),
        Thing::Face { mesh, topology, face, .. } => {
            let face = topology.faces.get(*face).filter(|face| !face.triangles.is_empty());
            let face = face.ok_or_else(|| Error::broken("the face does not belong to this body"))?;
            used(mesh, face.triangles.iter().map(|&t| t as usize))
        }
        Thing::Edge(edge) => edge.facets(FACETS, &[])?.into_iter().map(|t| edge.curve.point(t)).collect(),
        Thing::Point(p) => vec![*p],
        Thing::Axis { .. } => return Err(Error::refused("an axis has no end, so nothing is farthest from it")),
    };
    let points: Vec<Vec3> = points.into_iter().map(|p| place.point(p)).collect();
    if points.is_empty() {
        return Err(Error::refused("an empty body has no largest distance"));
    }
    if !points.iter().all(|p| p.is_finite()) {
        return Err(none());
    }
    Ok(points)
}

fn used(mesh: &crate::Mesh, triangles: impl Iterator<Item = usize>) -> Vec<Vec3> {
    let mut seen = vec![false; mesh.points.len()];
    let mut points = Vec::new();
    for t in triangles {
        let at = mesh.triangles[t];
        for (&number, p) in at.iter().zip(corners(mesh, t)) {
            if !std::mem::replace(&mut seen[number as usize], true) {
                points.push(p);
            }
        }
    }
    points
}

/// The farthest pair of corners, and pairs that are nearly as far: for each corner of the first the farthest one of
/// the second. Of very many corners, one of each small part of the surface stands for the others.
fn candidates([a, b]: &[Points; 2]) -> Vec<(f64, [Vec3; 2])> {
    // To and fro finds a good pair at once, mostly the best one.
    let mut p = a.point(0);
    let mut start = (0.0, [p, b.point(0)]);
    for _ in 0..8 {
        let q = b.farthest(p, 0.0).map_or(p, |found| found.1);
        p = a.farthest(q, 0.0).map_or(p, |found| found.1);
        if (p - q).length() > start.0 {
            start = ((p - q).length(), [p, q]);
        }
    }
    // Where one corner stands for its neighbours, it can fall short of them by a little more.
    let margin = MARGIN.max(start.0 * 1e-3);
    let mut best = start.0;
    let mut pairs = vec![start];
    for p in a.thinned(THINNED, b.middle()) {
        if let Some((d, q)) = b.farthest(p, (best - margin).max(0.0)) {
            best = best.max(d);
            pairs.push((d, [p, q]));
        }
    }
    pairs.retain(|pair| pair.0 >= best - margin);
    pairs
}

/// The farthest pair, and of the others those that lie farthest from all before them.
fn spread(pairs: &[(f64, [Vec3; 2])]) -> Vec<[Vec3; 2]> {
    let beside = |a: &[Vec3; 2], b: &[Vec3; 2]| (a[0] - b[0]).length() + (a[1] - b[1]).length();
    let Some(first) = pairs.iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1) else { return Vec::new() };
    let mut chosen = vec![first];
    let mut alone: Vec<f64> = pairs.iter().map(|pair| beside(&pair.1, &first)).collect();
    while chosen.len() < STARTS {
        let farthest = (0..pairs.len()).max_by(|&a, &b| alone[a].total_cmp(&alone[b]));
        let Some(next) = farthest.filter(|&i| alone[i] > SAME).map(|i| pairs[i].1) else { break };
        chosen.push(next);
        for (alone, pair) in alone.iter_mut().zip(pairs) {
            *alone = alone.min(beside(&pair.1, &next));
        }
    }
    chosen
}

/// From two corners to the places on the exact things where the distance does not grow any more: the farthest place of
/// one from the other in turn.
fn climb(sides: &[Side; 2], from: [Vec3; 2]) -> Result<Gap> {
    let step = |near: [Vec3; 2], to: Vec3| -> Result<[Vec3; 2]> {
        let p = sides[0].farthest_from(to, near[0])?;
        let q = sides[1].farthest_from(p, near[1])?;
        Ok([p, q])
    };
    let length = |[p, q]: [Vec3; 2]| (p - q).length();
    let mut points = step(from, from[1])?;
    for _ in 0..STEPS {
        let mut next = step(points, points[1])?;
        // Where each turn only takes a small part of the way, a jump ahead saves most of them.
        let jumped = step(next, next[1] + (next[1] - points[1]) * 8.0)?;
        if length(jumped) > length(next) {
            next = jumped;
        }
        let gain = length(next) - length(points);
        if gain > 0.0 {
            points = next;
        }
        if gain <= LITTLE {
            break;
        }
    }
    Ok(Gap { distance: length(points), points })
}
