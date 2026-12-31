// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles that face away from their surface, or lie too far from it, get other diagonals and here and there a new
//! point.
//!
//! Between a side with its own points and the next line of a net a triangle can be so narrow that it stands upright or
//! folds over, above all where the surface is twisted. Then the other diagonal of two triangles is often the better
//! one. Where it is not, the edge between the two gets a point in its middle, and where that does not help
//! either, the two get one somewhere inside. Last of all a point with triangles all around it is moved. The sides of
//! the net stay as they are.

use num::Vec3;
use std::collections::BTreeMap;
use std::ops::Range;

/// The cosine of the largest angle at which a triangle may stand on its surface before something else is tried.
const LEAST: f64 = 0.1;
/// The cosine of the angle between two triangles of the net from which on they are looked at: 60 degrees.
const TURNED: f64 = 0.5;
/// The share of what the triangles lack that a new point has to make good.
const WORTH: f64 = 0.2;

/// Into so many parts the sides of a triangle are divided to look for the place of a new point inside.
const PARTS: u32 = 8;

/// A point with more triangles around it than this is not moved.
const MOST_AROUND: usize = 32;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Corner {
    /// Its u and v.
    pub place: [f64; 2],
    pub at: Vec3,
    pub point: u32,
    /// Where a line has no length, as in a pole, u (0) or v (1) can be anything.
    pub free: Option<usize>,
}

pub(crate) type Triangle = [Corner; 3];

/// What the triangles should be close to.
pub(crate) trait Shape {
    fn point(&self, u: f64, v: f64) -> Vec3;
    /// `None` where there is none, as in a pole.
    fn normal(&self, u: f64, v: f64) -> Option<Vec3>;
    /// How far `at` is from the surface. Its place is near this u and v.
    fn gap(&self, u: f64, v: f64, at: Vec3) -> f64;
}

/// The place on the surface that belongs to a mean of the corners, and the point there on the triangle. The weights
/// add up to 1.
fn mean(triangle: &Triangle, weights: [f64; 3]) -> ([f64; 2], Vec3) {
    let place = [0, 1].map(|axis| {
        let bound = triangle.iter().zip(weights).filter(|(corner, _)| corner.free != Some(axis));
        let (sum, all) = bound.fold((0.0, 0.0), |(sum, all), (corner, w)| (sum + w * corner.place[axis], all + w));
        if all == 0.0 { triangle[0].place[axis] } else { sum / all }
    });
    let at = triangle.iter().zip(weights).fold(Vec3::ZERO, |sum, (corner, w)| sum + corner.at * w);
    (place, at)
}

/// How far a triangle lies from the surface, at twelve places that divide its sides and its heights in four.
pub(crate) fn off_surface(shape: &impl Shape, triangle: &Triangle) -> f64 {
    let mut most = 0.0f64;
    for i in 0..4u32 {
        // The corners are on the surface.
        for j in if i == 0 { 1..4 } else { 0..5 - i } {
            let ([u, v], at) = mean(triangle, [i, j, 4 - i - j].map(|share| f64::from(share) / 4.0));
            most = most.max(shape.gap(u, v, at));
        }
    }
    most
}

/// The least cosine between the normal of a triangle and those of the surface at its corners.
fn facing(shape: &impl Shape, triangle: &Triangle) -> f64 {
    let [a, b, c] = triangle.map(|corner| corner.at);
    let Some(own) = (b - a).cross(c - a).unit() else { return -1.0 };
    // A little inside, because the surface can have a kink along a side of the triangle.
    let near = [0, 1, 2].map(|k| mean(triangle, [0, 1, 2].map(|i| if i == k { 0.998 } else { 0.001 })).0);
    near.into_iter().filter_map(|[u, v]| shape.normal(u, v)).fold(1.0, |least, there| least.min(there.dot(own)))
}

/// 0 for a triangle that is good enough, more for a worse one.
fn lack(shape: &impl Shape, triangle: &Triangle, distance: f64) -> f64 {
    let steep = facing(shape, triangle) / LEAST;
    1.0 - if steep < 0.0 { steep } else { steep.min(distance / off_surface(shape, triangle)).min(1.0) }
}

/// The triangles of the net that face away from the surface at a corner. The net is close enough everywhere, but where
/// the surface is twisted along straight lines, one step can turn by more than a right angle. The two triangles of a
/// step follow each other, and each has the direction of one end of it: only where they differ is the surface asked,
/// because that takes several times as long as making the net.
fn turned_away(shape: &impl Shape, net: &[Triangle]) -> Vec<usize> {
    let across = |triangle: &Triangle| {
        let [a, b, c] = triangle.map(|corner| corner.at);
        (b - a).cross(c - a)
    };
    let mut found: Vec<usize> = Vec::new();
    let mut last = Vec3::ZERO;
    for (i, triangle) in net.iter().enumerate() {
        let own = across(triangle);
        // Compared as squares: a root for each triangle takes longer than all of the rest here
        let same = own.dot(last);
        if i > 0 && (same <= 0.0 || same * same < TURNED * TURNED * own.dot(own) * last.dot(last)) {
            found.extend([i - 1, i].into_iter().filter(|&k| facing(shape, &net[k]) < 0.0));
        }
        last = own;
    }
    found.dedup();
    found
}

/// The places inside a triangle at which a new point is tried.
fn inside(triangle: &Triangle) -> impl Iterator<Item = [f64; 2]> {
    let share = |i: u32| f64::from(i) / f64::from(PARTS);
    (1..PARTS - 1).flat_map(move |i| (1..PARTS - i).map(move |j| mean(triangle, [i, j, PARTS - i - j].map(share)).0))
}

/// The triangles around a corner of triangle `i`, or `None` when they do not close around it, as on a side of the net,
/// or when some have it in another place, as where a closed surface begins.
fn around_point(
    triangles: &[Triangle],
    edges: &BTreeMap<(u32, u32), usize>,
    i: usize,
    corner: Corner,
) -> Option<Vec<usize>> {
    let mut found: Vec<usize> = Vec::new();
    let mut next = i;
    while found.first() != Some(&next) {
        if corner.free.is_some() || found.len() == MOST_AROUND {
            return None;
        }
        found.push(next);
        let triangle = &triangles[next];
        let k = triangle.iter().position(|c| c.point == corner.point && c.place == corner.place)?;
        next = *edges.get(&(corner.point, triangle[(k + 2) % 3].point))?;
    }
    Some(found)
}

fn sides(triangle: &Triangle) -> [(u32, u32); 3] {
    [0, 1, 2].map(|k| (triangle[k].point, triangle[(k + 1) % 3].point))
}

/// Mends the triangles and, where it helps, their neighbours. Those of `net`, the regular ones inside, are known to be
/// close enough, and only those that face away from the surface are touched. New points come behind the others in
/// `points`.
pub(crate) fn mend(
    shape: &impl Shape,
    points: &mut Vec<Vec3>,
    triangles: &mut Vec<Triangle>,
    net: Range<usize>,
    distance: f64,
) {
    let lack = |triangle: &Triangle| lack(shape, triangle, distance);
    let mut open: Vec<usize> = turned_away(shape, &triangles[net.clone()]).into_iter().map(|i| net.start + i).collect();
    open.extend((0..triangles.len()).filter(|i| !net.contains(i) && lack(&triangles[*i]) > 0.0));
    if open.is_empty() {
        return;
    }
    let mut edges: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    for (i, triangle) in triangles.iter().enumerate() {
        edges.extend(sides(triangle).map(|side| (side, i)));
    }
    // Each change makes the sum of all squares smaller, so this ends. The limit is for changes in the last digits.
    for _ in 0..100 * triangles.len() {
        let Some(i) = open.pop() else { return };
        let triangle = triangles[i];
        let own = lack(&triangle);
        if own == 0.0 {
            continue;
        }
        let mut turned: Option<(f64, usize, Vec<Triangle>)> = None;
        let (mut divided, mut opened) = (None, None);
        for k in 0..3 {
            let [a, b, c] = [0, 1, 2].map(|step| triangle[(k + step) % 3]);
            let Some(&j) = edges.get(&(b.point, a.point)) else { continue };
            let other = triangles[j];
            let Some(d) = other.into_iter().find(|o| o.point != a.point && o.point != b.point) else { continue };
            // Where a closed surface begins, both have other places for the same points.
            let has = |corner: Corner| other.iter().any(|o| o.point == corner.point && o.place == corner.place);
            if !has(a) || !has(b) {
                continue;
            }
            let before = own.powi(2) + lack(&other).powi(2);
            let better = |best: &mut Option<(f64, usize, Vec<Triangle>)>, share: f64, new: Vec<Triangle>| {
                let after: f64 = new.iter().map(|triangle| lack(triangle).powi(2)).sum();
                if after < (1.0 - share) * before && best.as_ref().is_none_or(|(least, ..)| after < *least) {
                    *best = Some((after, j, new));
                }
            };
            if !edges.contains_key(&(c.point, d.point)) && !edges.contains_key(&(d.point, c.point)) {
                better(&mut turned, 1e-9, vec![[a, d, c], [d, b, c]]);
            }
            let around = |place: [f64; 2]| {
                let at = shape.point(place[0], place[1]);
                let m = Corner { place, at, point: points.len() as u32, free: None };
                vec![[a, m, c], [m, b, c], [b, m, d], [m, a, d]]
            };
            better(&mut divided, WORTH, around(mean(&[a, b, c], [0.5, 0.5, 0.0]).0));
            // Along a side the surface can turn by more than a right angle between two points, and mostly near one of
            // them. A triangle that stands at half of that turn to both ends in a place that the middle does not show.
            if turned.is_none() && divided.is_none() {
                for place in inside(&[a, b, c]).chain(inside(&[b, a, d])) {
                    better(&mut opened, WORTH, around(place));
                }
            }
        }
        let Some((_, j, new)) = turned.or(divided).or(opened) else {
            // A corner that stands badly to a side whose ends face apart stays one, whatever is added. It has to move.
            let mut moved: Option<(f64, Vec<usize>, Corner)> = None;
            for corner in triangle {
                let Some(ring) = around_point(triangles, &edges, i, corner) else { continue };
                let sum = |to: Corner| -> f64 {
                    let new = |&t: &usize| triangles[t].map(|c| if c.point == to.point { to } else { c });
                    ring.iter().map(|t| lack(&new(t)).powi(2)).sum()
                };
                let before = sum(corner);
                for place in ring.iter().flat_map(|&t| inside(&triangles[t])) {
                    let to = Corner { place, at: shape.point(place[0], place[1]), ..corner };
                    let after = sum(to);
                    if after < (1.0 - WORTH) * before && moved.as_ref().is_none_or(|(least, ..)| after < *least) {
                        moved = Some((after, ring.clone(), to));
                    }
                }
            }
            if let Some((_, ring, to)) = moved {
                points[to.point as usize] = to.at;
                for &t in &ring {
                    triangles[t] = triangles[t].map(|c| if c.point == to.point { to } else { c });
                }
                open.extend(ring);
            }
            continue;
        };
        for side in sides(&triangle).into_iter().chain(sides(&triangles[j])) {
            edges.remove(&side);
        }
        if let [[_, m, _], _, _, _] = new[..] {
            points.push(m.at);
        }
        let numbers = [i, j, triangles.len(), triangles.len() + 1];
        for (number, triangle) in numbers.into_iter().zip(new) {
            if number < triangles.len() {
                triangles[number] = triangle;
            } else {
                triangles.push(triangle);
            }
            edges.extend(sides(&triangle).map(|side| (side, number)));
            open.push(number);
        }
    }
}
