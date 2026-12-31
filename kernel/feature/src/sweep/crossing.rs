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

use body::{Body, Shapes, many};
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
/// So many leaves of the tree are searched by one thread at a time.
const LEAVES: usize = 512;

/// Where two parts of the skin meet.
struct Meeting {
    at: Vec3,
    /// They pass through each other, or one lies on the other from the same side.
    crosses: bool,
}

/// Refused when two parts of the skin of a body cross or touch each other away from where the skin joins them. The same
/// body gives the same answer and the same place. With `may_touch` only crossings are refused: for an outline whose own
/// parts touch.
pub(crate) fn apart(shapes: &Shapes, body: &Body, may_touch: bool) -> Result<()> {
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

/// Where two parts of the skin of a body cross or touch each other away from where the skin joins them, and whether they
/// cross: for steps that say in their own words what is wrong.
pub(crate) fn meets_itself(shapes: &Shapes, body: &Body) -> Option<(Vec3, bool)> {
    meeting(shapes, body).map(|Meeting { at, crosses }| (at, crosses))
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
    let coarse = |t: usize| if curved(t) { BESIDE } else { 0.0 };
    let tolerance = |i: usize, j: usize| if spline(i) || spline(j) { TOUCH_SPLINE } else { TOUCH };
    // Most pairs of neighbours and of near triangles are told apart at once
    let is_near = |i: usize, j: usize| {
        let (one, two) = (&triangles[i], &triangles[j]);
        if one.is_flat_sliver() || two.is_flat_sliver() {
            return false;
        }
        let margin = coarse(i) + coarse(j) + tolerance(i, j);
        let (shared, count) = shared(&mesh.triangles[i], &mesh.triangles[j]);
        if count > 0 {
            return facets::folded(one, two, &shared[..count], margin).is_some();
        }
        let apart = |a: &Triangle, b: &Triangle| a.separated(b, margin) || a.is_beyond(b, margin);
        !apart(one, two) && !apart(two, one) && one.gap(two).distance <= margin
    };
    let mut near: Vec<(u32, u32)> = many::pieces(boxes.leaves(), LEAVES, |leaves| {
        let mut own = Vec::new();
        for leaf in leaves {
            boxes.pairs(leaf, widest, &mut |i, j| {
                if is_near(i as usize, j as usize) {
                    own.push((i, j));
                }
            });
        }
        own
    })
    .concat();
    // The first meeting is the one of the first triangles, whatever the tree is like
    near.sort_unstable();
    for (i, j) in near {
        let (i, j) = (i as usize, j as usize);
        let (one, two) = (&triangles[i], &triangles[j]);
        let tolerance = tolerance(i, j);
        let mut margin = coarse(i) + coarse(j) + tolerance;
        let (shared, count) = shared(&mesh.triangles[i], &mesh.triangles[j]);
        if count > 0 {
            if let Some(at) = facets::folded(one, two, &shared[..count], margin) {
                return Some(Meeting { at, crosses: true });
            }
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
    touch
}

/// Which corners two triangles have in common, by their places in both, and how many.
fn shared(one: &[u32; 3], two: &[u32; 3]) -> ([[usize; 2]; 3], usize) {
    let (mut shared, mut count) = ([[0; 2]; 3], 0);
    for (a, corner) in one.iter().enumerate() {
        if let Some(b) = two.iter().position(|other| other == corner) {
            shared[count] = [a, b];
            count += 1;
        }
    }
    (shared, count)
}

/// The triangles with their neighbours across the edges.
struct Skin<'a> {
    triangles: &'a [Triangle],
    corners: &'a [[u32; 3]],
    /// Made when it is first asked for.
    beside: Option<Around>,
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
            let beside = self.beside.get_or_insert_with(|| Around::new(corners));
            (*last, *middle) = (from, at);
            reached.clear();
            reached.insert(from);
            let mut open = vec![from];
            while let Some(t) = open.pop() {
                for next in beside.across(corners, t) {
                    if !reached.contains(&next) && self.triangles[next].distance(at) <= LOCAL {
                        reached.insert(next);
                        open.push(next);
                    }
                }
            }
        }
        reached.contains(&to)
    }
}

/// Which triangles stand around each point: of the point `p` those of `list` from `starts[p]` to `starts[p + 1]`.
struct Around {
    starts: Vec<u32>,
    list: Vec<u32>,
}

impl Around {
    fn new(triangles: &[[u32; 3]]) -> Around {
        let count = triangles.iter().flatten().max().map_or(0, |last| *last as usize + 1);
        let mut starts = vec![0u32; count + 1];
        for &corner in triangles.iter().flatten() {
            starts[corner as usize + 1] += 1;
        }
        for i in 0..count {
            starts[i + 1] += starts[i];
        }
        let (mut next, mut list) = (starts.clone(), vec![0; 3 * triangles.len()]);
        for (t, corners) in triangles.iter().enumerate() {
            for &corner in corners {
                list[next[corner as usize] as usize] = t as u32;
                next[corner as usize] += 1;
            }
        }
        Around { starts, list }
    }

    /// The triangles across the three edges of one.
    fn across(&self, corners: &[[u32; 3]], t: usize) -> impl Iterator<Item = usize> {
        (0..3).flat_map(move |side| {
            let (a, b) = (corners[t][side], corners[t][(side + 1) % 3]);
            let around = self.starts[a as usize] as usize..self.starts[a as usize + 1] as usize;
            let others = self.list[around].iter().map(|&other| other as usize);
            others.filter(move |&other| other != t && corners[other].contains(&b))
        })
    }
}
