// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Does a skin run through itself?
//!
//! Wherever two parts of a mesh cross, a side of one triangle goes through another triangle. So each side is held against
//! each triangle near it: no sample can miss a crossing in the middle of long facets.

use super::{SAME, at, missing};
use body::{Body, Mesh};
use num::{Result, Vec3};
use std::collections::BTreeMap;
use std::ops::Range;

/// A side of a triangle that goes through another one.
pub(super) struct Crossing {
    /// The triangle with the side, and the one that it goes through.
    pub triangles: [u32; 2],
    pub place: Vec3,
}

/// The cosine of the largest angle, about 25 degrees, between two triangles that go on into each other.
const STRAIGHT: f64 = 0.9;

/// The lowest and the highest corner of a box.
type Extent = [[f64; 3]; 2];

/// So many boxes are not halved any more.
const FEW: usize = 8;

/// A place where the mesh crosses itself by more than a millionth of a millimetre. Triangles that share a corner are
/// not compared.
pub(super) fn crossing(mesh: &Mesh) -> Option<Crossing> {
    let corners = |t: u32| mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
    let mut sides: BTreeMap<(u32, u32), [u32; 2]> = BTreeMap::new();
    for (t, [a, b, c]) in (0u32..).zip(&mesh.triangles) {
        for (a, b) in [(*a, *b), (*b, *c), (*c, *a)] {
            sides.entry((a.min(b), a.max(b))).and_modify(|both| both[1] = t).or_insert([t, t]);
        }
    }
    let lines: Vec<(u32, u32, u32)> = sides.iter().map(|((a, b), both)| (*a, *b, both[0])).collect();
    let line_boxes: Vec<Extent> =
        lines.iter().map(|(a, b, _)| extent(&[mesh.points[*a as usize], mesh.points[*b as usize]])).collect();
    let boxes: Vec<Extent> = (0..mesh.triangles.len() as u32).map(|t| extent(&corners(t))).collect();
    let mut found = None;
    let mut look = |line: u32, t: u32| {
        let (a, b, from) = lines[line as usize];
        let numbers = mesh.triangles[t as usize];
        if numbers.contains(&a) || numbers.contains(&b) {
            return false;
        }
        // A side at which the skin goes on straight, or nearly so, is no border
        let border = |k: usize| {
            let (a, b) = (numbers[k], numbers[(k + 1) % 3]);
            let normals = sides.get(&(a.min(b), a.max(b))).map(|both| both.map(|t| normal(corners(t))));
            !matches!(normals, Some([Some(one), Some(two)]) if one.dot(two) > STRAIGHT)
        };
        let ends = [mesh.points[a as usize], mesh.points[b as usize]];
        let place = through(ends, corners(t), [border(0), border(1), border(2)]);
        found = place.map(|place| Crossing { triangles: [from, t], place });
        found.is_some()
    };
    pairs([&line_boxes, &boxes], &mut look);
    found
}

/// Refuses a surface body that has grown through itself.
pub(crate) fn alone(body: &Body) -> Result<()> {
    match crossing(&body.mesh) {
        Some(Crossing { place, .. }) => {
            Err(missing(&format!("a surface body that goes on until it runs into itself, near {}", at(place))))
        }
        None => Ok(()),
    }
}

/// Where a line goes through a triangle. Both ends have to stick out by more than `SAME`, and the place has to be as far
/// inside of the sides that are borders.
fn through([p, q]: [Vec3; 2], [a, b, c]: [Vec3; 3], borders: [bool; 3]) -> Option<Vec3> {
    let normal = normal([a, b, c])?;
    let [above, below] = [p, q].map(|end| (end - a).dot(normal));
    if above * below >= 0.0 || above.abs().min(below.abs()) <= SAME {
        return None;
    }
    let place = p + (q - p) * (above / (above - below));
    let inside = |((from, to), border): ((Vec3, Vec3), bool)| {
        let least = if border { SAME } else { 0.0 };
        (to - from).unit().is_some_and(|way| normal.cross(way).dot(place - from) >= least)
    };
    [(a, b), (b, c), (c, a)].into_iter().zip(borders).all(inside).then_some(place)
}

fn normal([a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    (b - a).cross(c - a).unit()
}

fn extent(points: &[Vec3]) -> Extent {
    let mut result = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for p in points {
        for (i, x) in [p.x, p.y, p.z].into_iter().enumerate() {
            result[0][i] = result[0][i].min(x);
            result[1][i] = result[1][i].max(x);
        }
    }
    result
}

/// Shows `look` the pairs, one of each list, whose boxes meet, until it is content.
fn pairs(boxes: [&[Extent]; 2], look: &mut dyn FnMut(u32, u32) -> bool) -> bool {
    let [one, two] = boxes.map(Heap::new);
    let mut open = vec![(0, 0)];
    while let Some((a, b)) = open.pop() {
        let (Some(first), Some(second)) = (one.nodes.get(a), two.nodes.get(b)) else { continue };
        if !meet(&first.extent, &second.extent) {
            continue;
        }
        match (first.below, second.below) {
            (None, None) => {
                for i in &one.order[first.range.clone()] {
                    for j in &two.order[second.range.clone()] {
                        if meet(&boxes[0][*i as usize], &boxes[1][*j as usize]) && look(*i, *j) {
                            return true;
                        }
                    }
                }
            }
            (Some(next), None) => open.extend(next.map(|a| (a, b))),
            (None, Some(next)) => open.extend(next.map(|b| (a, b))),
            // The larger heap is halved, so both get small together
            (Some(_), Some(next)) if second.range.len() > first.range.len() => open.extend(next.map(|b| (a, b))),
            (Some(next), Some(_)) => open.extend(next.map(|a| (a, b))),
        }
    }
    false
}

fn meet(one: &Extent, two: &Extent) -> bool {
    (0..3).all(|k| one[0][k] <= two[1][k] && two[0][k] <= one[1][k])
}

/// Boxes in larger boxes: each holds half of those in the one above it.
struct Heap {
    /// The numbers of the boxes; every node has a range of them.
    order: Vec<u32>,
    nodes: Vec<Node>,
}

struct Node {
    extent: Extent,
    range: Range<usize>,
    /// The nodes of its two halves; none when it holds `FEW` boxes at most.
    below: Option<[usize; 2]>,
}

impl Heap {
    fn new(boxes: &[Extent]) -> Heap {
        let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
        let around = |order: &[u32]| {
            let mut all = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
            for i in order {
                let own = &boxes[*i as usize];
                for k in 0..3 {
                    all[0][k] = all[0][k].min(own[0][k]);
                    all[1][k] = all[1][k].max(own[1][k]);
                }
            }
            all
        };
        let mut nodes = vec![Node { extent: around(&order), range: 0..order.len(), below: None }];
        let mut next = 0;
        while next < nodes.len() {
            let Node { extent, range, .. } = &nodes[next];
            let (range, long) = (range.clone(), |k: usize| extent[1][k] - extent[0][k]);
            if range.len() > FEW {
                let k = (1..3).fold(0, |best, k| if long(k) > long(best) { k } else { best });
                let middle = |i: &u32| boxes[*i as usize][0][k] + boxes[*i as usize][1][k];
                let half = range.len() / 2;
                order[range.clone()].select_nth_unstable_by(half, |a, b| middle(a).total_cmp(&middle(b)));
                nodes[next].below = Some([nodes.len(), nodes.len() + 1]);
                for part in [range.start..range.start + half, range.start + half..range.end] {
                    nodes.push(Node { extent: around(&order[part.clone()]), range: part, below: None });
                }
            }
            next += 1;
        }
        Heap { order, nodes }
    }
}
