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

/// So many boxes of each kind are compared one by one.
const FEW: usize = 16;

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
    let all = [(0..lines.len() as u32).collect(), (0..boxes.len() as u32).collect()];
    pairs([&line_boxes, &boxes], &all, &mut look);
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

/// Shows `look` the pairs, one of each list, whose boxes meet, until it is content. A pair can come more than once.
fn pairs(boxes: [&[Extent]; 2], lists: &[Vec<u32>; 2], look: &mut dyn FnMut(u32, u32) -> bool) -> bool {
    let of = |list: usize, i: u32| &boxes[list][i as usize];
    let work = |lists: &[Vec<u32>; 2]| lists[0].len() * lists[1].len();
    let halves = (0..3).map(|k| {
        let mut middles: Vec<f64> = lists[1].iter().map(|i| (of(1, *i)[0][k] + of(1, *i)[1][k]) / 2.0).collect();
        middles.sort_unstable_by(f64::total_cmp);
        let cut = middles.get(middles.len() / 2).copied().unwrap_or(0.0);
        let part = |list: usize, low: bool| -> Vec<u32> {
            let there = |i: &u32| if low { of(list, *i)[0][k] <= cut } else { of(list, *i)[1][k] >= cut };
            lists[list].iter().copied().filter(there).collect()
        };
        [true, false].map(|low| [part(0, low), part(1, low)])
    });
    let best = (work(lists) > FEW * FEW)
        .then(|| halves.min_by_key(|halves| halves.iter().map(work).sum::<usize>()))
        .flatten()
        // Long boxes lie in both halves. Where that saves too little, halving would never end
        .filter(|halves| 10 * halves.iter().map(work).sum::<usize>() < 9 * work(lists));
    if let Some(halves) = best {
        return halves.iter().any(|half| pairs(boxes, half, look));
    }
    lists[0].iter().any(|i| {
        let one = of(0, *i);
        lists[1].iter().any(|j| {
            let other = of(1, *j);
            (0..3).all(|k| one[0][k] <= other[1][k] && other[0][k] <= one[1][k]) && look(*i, *j)
        })
    })
}
