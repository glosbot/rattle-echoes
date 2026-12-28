// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether the skin of a swept body crosses or touches itself where the path comes back.
//!
//! A tree of boxes finds the pairs of triangles that lie close to each other. Neighbours only count when they are folded
//! onto or through each other. Other pairs are compared as they are when both lie in planes; those on curved surfaces
//! lie up to `geom::DISTANCE` beside them, so their places are looked for again on the exact surfaces. Parts that the
//! skin joins within a short way (`LOCAL`) are one sheet and never count against each other.

mod exact;
mod facets;
mod tree;

use body::{Body, Shapes};
use facets::Triangle;
use geom::{DISTANCE, Surface};
use num::{Error, Result, Vec3};
use std::collections::{HashMap, HashSet};

/// Flat walls and walls on planes, cylinders, cones, balls and rings this close touch, in millimetres: the distance at
/// which two surfaces are the same one (`body::measure::SAME`).
const TOUCH: f64 = 1e-6;
/// The same where one wall is a spline surface, which follows the true way of the outline within 0.00001 mm.
const TOUCH_SPLINE: f64 = 2e-5;
/// How far a facet of a curved surface lies from it at most, in millimetres: for the first, coarse search.
const BESIDE: f64 = 1.25 * DISTANCE;
/// Parts that the skin joins inside a ball of this radius around a meeting place are neighbours, in millimetres.
const LOCAL: f64 = 0.01;
/// After a first touch so many more pairs on curved walls are searched for a crossing.
const MORE: usize = 1000;

/// Where two parts of the skin meet.
struct Meeting {
    at: Vec3,
    /// They pass through each other, or one lies on the other from the same side.
    crosses: bool,
}

/// Refused when two parts of the skin of a body cross or touch each other away from where the skin joins them. The same
/// body gives the same answer and the same place. With `may_touch` only crossings are refused: for an outline whose own
/// parts touch.
pub(super) fn apart(shapes: &Shapes, body: &Body, may_touch: bool) -> Result<()> {
    match meeting(shapes, body) {
        None => Ok(()),
        Some(Meeting { crosses: false, .. }) if may_touch => Ok(()),
        Some(Meeting { at, crosses }) => {
            let what = if crosses { "leads the body through itself" } else { "makes the body touch itself" };
            // Adding zero turns -0 into 0
            let [x, y, z] = [at.x, at.y, at.z].map(|v| (v * 1000.0).round() / 1000.0 + 0.0);
            Err(Error::refused(format!("the path {what} near ({x}, {y}, {z})")))
        }
    }
}

/// The first crossing, or else the first touch.
fn meeting(shapes: &Shapes, body: &Body) -> Option<Meeting> {
    let mesh = &body.mesh;
    let surface = |t: usize| &shapes.surfaces[mesh.surfaces[t] as usize];
    let curved = |t: usize| !matches!(surface(t), Surface::Plane { .. });
    let spline = |t: usize| matches!(surface(t), Surface::Spline(_));
    let triangles: Vec<Triangle> =
        mesh.triangles.iter().map(|t| Triangle::new(t.map(|i| mesh.points[i as usize]))).collect();
    let boxes = tree::Tree::new(&triangles);
    let mut grounds: HashMap<u32, exact::Ground> = HashMap::new();
    for &number in &mesh.surfaces {
        grounds.entry(number).or_insert_with(|| exact::Ground::new(&shapes.surfaces[number as usize]));
    }
    let ground = |t: usize| &grounds[&mesh.surfaces[t]];
    // How far each facet lies beside its surface, measured when it is first needed
    let mut measured = vec![-1.0; triangles.len()];
    let mut beside = move |t: usize, triangle: &Triangle| {
        if measured[t] < 0.0 {
            measured[t] = ground(t).beside(triangle);
        }
        measured[t]
    };
    let widest = 2.0 * BESIDE + TOUCH_SPLINE;
    let last = (usize::MAX, Vec3::ZERO, HashSet::new());
    let mut skin = Skin { triangles: &triangles, corners: &mesh.triangles, beside: None, last };
    let (mut touch, mut more) = (None, MORE);
    let mut near = Vec::new();
    for (i, one) in triangles.iter().enumerate() {
        if one.is_flat_sliver() {
            continue;
        }
        near.clear();
        boxes.near(i, widest, &mut near);
        near.sort_unstable();
        for &j in &near {
            let j = j as usize;
            let two = &triangles[j];
            if two.is_flat_sliver() {
                continue;
            }
            let tolerance = if spline(i) || spline(j) { TOUCH_SPLINE } else { TOUCH };
            let coarse = |t: usize| if curved(t) { BESIDE } else { 0.0 };
            let mut margin = coarse(i) + coarse(j) + tolerance;
            let (mut shared, mut count) = ([[0; 2]; 3], 0);
            for (a, corner) in mesh.triangles[i].iter().enumerate() {
                if let Some(b) = mesh.triangles[j].iter().position(|other| other == corner) {
                    shared[count] = [a, b];
                    count += 1;
                }
            }
            if count > 0 {
                if let Some(at) = facets::folded(one, two, &shared[..count], margin) {
                    return Some(Meeting { at, crosses: true });
                }
                continue;
            }
            if one.separated(two, margin) || two.separated(one, margin) {
                continue;
            }
            let gap = one.gap(two);
            let at = (gap.on_one + gap.on_two) * 0.5;
            if gap.distance > margin || skin.joins(i, j, at) {
                continue;
            }
            let slack = [beside(i, one) + tolerance, beside(j, two) + tolerance];
            margin = slack[0] + slack[1] - tolerance;
            if gap.distance > margin {
                continue;
            }
            // Facets that pass through each other by more than they lie beside their surfaces: so do the surfaces
            if gap.distance == 0.0
                && let Some(at) = facets::through(one, two, margin)
            {
                return Some(Meeting { at, crosses: true });
            }
            let found = if curved(i) || curved(j) {
                if touch.is_some() {
                    if more == 0 {
                        continue;
                    }
                    more -= 1;
                }
                // The search goes over the curved one, so that its rim against a plane is found
                let (a, b) = if curved(i) { (i, j) } else { (j, i) };
                let pair = |a: usize, b: usize| exact::Pair {
                    one: &triangles[a],
                    two: &triangles[b],
                    sheets: [ground(a).sheet(&triangles[a]), ground(b).sheet(&triangles[b])],
                    tolerance,
                    slack: if a == i { slack } else { [slack[1], slack[0]] },
                };
                let first = pair(a, b).meeting();
                if first.is_none() && curved(a) && curved(b) { pair(b, a).meeting() } else { first }
            } else {
                Some(facets::flat(one, two, &gap, tolerance))
            };
            // The meeting on the exact surfaces can lie elsewhere than the nearest places of the facets
            match found.filter(|found| !curved(i) && !curved(j) || !skin.joins(i, j, found.at)) {
                Some(found) if found.crosses => return Some(found),
                Some(found) => touch = touch.or(Some(found)),
                None => {}
            }
        }
    }
    touch
}

/// The triangles with their neighbours across the edges.
struct Skin<'a> {
    triangles: &'a [Triangle],
    corners: &'a [[u32; 3]],
    /// Made when it is first asked for.
    beside: Option<Vec<[u32; 3]>>,
    /// The last ball that was walked: from which triangle, around which place, and what was reached.
    last: (usize, Vec3, HashSet<usize>),
}

impl Skin<'_> {
    /// Whether the skin leads from one triangle to the other without leaving a small ball around `at`. One ball is good
    /// for all places close to its middle: the pairs of one triangle are asked one after the other.
    fn joins(&mut self, from: usize, to: usize, at: Vec3) -> bool {
        let (last, middle, reached) = &mut self.last;
        if *last != from || (at - *middle).length() > LOCAL / 4.0 {
            let corners = self.corners;
            let beside = self.beside.get_or_insert_with(|| neighbours(corners));
            (*last, *middle) = (from, at);
            reached.clear();
            reached.insert(from);
            let mut open = vec![from];
            while let Some(t) = open.pop() {
                for &next in &beside[t] {
                    let next = next as usize;
                    if next < corners.len() && !reached.contains(&next) && self.triangles[next].distance(at) <= LOCAL {
                        reached.insert(next);
                        open.push(next);
                    }
                }
            }
        }
        reached.contains(&to)
    }
}

/// For each triangle the ones across its three edges; `u32::MAX` at a free border.
fn neighbours(triangles: &[[u32; 3]]) -> Vec<[u32; 3]> {
    let mut edges: Vec<([u32; 2], u32, u32)> = Vec::with_capacity(3 * triangles.len());
    for (t, corners) in triangles.iter().enumerate() {
        for side in 0..3 {
            let (a, b) = (corners[side], corners[(side + 1) % 3]);
            edges.push(([a.min(b), a.max(b)], t as u32, side as u32));
        }
    }
    edges.sort_unstable();
    let mut result = vec![[u32::MAX; 3]; triangles.len()];
    for pair in edges.windows(2) {
        let ((one, t, side), (two, u, other)) = (pair[0], pair[1]);
        if one == two {
            result[t as usize][side as usize] = u;
            result[u as usize][other as usize] = t;
        }
    }
    result
}
