// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Divides triangles that lie in one plane, and touch or cover each other there, along all lines that others leave on
//! them.

use super::boxes::{Box3, Tree};
use super::meet::Triangle;
use super::net::filled;
use super::place::{Flat, Places, Plane};
use std::cmp::Ordering::{Equal, Less};
use std::collections::HashSet;

/// A line on the plane of a region.
#[derive(Clone, Copy)]
pub struct Line {
    pub ends: [u32; 2],
    pub from: Origin,
}

/// What makes a line. Two lines cross in a point that is known from what made them.
#[derive(Clone, Copy)]
pub enum Origin {
    /// The side of a triangle, between two corners.
    Side,
    /// The plane of this triangle, which crosses the region.
    Crossing(u32),
}

/// A piece of a region that nothing divides any more.
pub struct Piece {
    /// Counter-clockwise around the normal of the region's plane.
    pub corners: [u32; 3],
    /// The numbers of the triangles that cover it.
    pub of: Vec<u32>,
}

/// The pieces of a region. `members` are the numbers of its triangles, all in the plane of the first one; `lines` and
/// `points` lie on them.
pub fn pieces(
    places: &mut Places,
    triangles: &[Triangle],
    members: &[u32],
    mut lines: Vec<Line>,
    points: &[u32],
) -> Result<Vec<Piece>, String> {
    let plane = &triangles[members[0] as usize].plane;
    let flat = plane.flat();
    // The members, counter-clockwise like the first one
    let own: Vec<[u32; 3]> = members
        .iter()
        .map(|&t| {
            let mut corners = triangles[t as usize].corners;
            if places.turn(flat, corners).is_lt() {
                corners.reverse();
            }
            corners
        })
        .collect();
    let mut known = HashSet::new();
    for corners in &own {
        for k in 0..3 {
            let ends = [corners[k], corners[(k + 1) % 3]];
            if known.insert([ends[0].min(ends[1]), ends[0].max(ends[1])]) {
                lines.push(Line { ends, from: Origin::Side });
            }
        }
    }
    let mut all: Vec<u32> = lines.iter().flat_map(|line| line.ends).chain(points.iter().copied()).collect();
    crossings(places, triangles, plane, flat, &lines, &mut all);
    all.sort_unstable();
    all.dedup();
    let short = divided(places, flat, &lines, &all);
    let frame = frame(places, flat, &all);
    let found = filled(places, flat, frame, &all, &short)?;
    let covers = |corners: &[u32; 3], t: &[u32; 3]| {
        corners.iter().all(|&p| (0..3).all(|k| places.turn(flat, [t[k], t[(k + 1) % 3], p]) != Less))
    };
    let boxes = own.iter().map(|corners| surround(places, corners)).collect();
    let tree = Tree::new(boxes);
    let mut pieces = Vec::with_capacity(found.len());
    for corners in found {
        if corners.iter().any(|corner| frame.contains(corner)) {
            continue;
        }
        let mut of = Vec::new();
        tree.each(&surround(places, &corners), |i| {
            if covers(&corners, &own[i as usize]) {
                of.push(members[i as usize]);
            }
            true
        });
        if !of.is_empty() {
            of.sort_unstable();
            pieces.push(Piece { corners, of });
        }
    }
    Ok(pieces)
}

fn surround(places: &Places, points: &[u32]) -> Box3 {
    let mut all = Box3::NOTHING;
    for &p in points {
        let near = places.near[p as usize];
        // The rounded places may be a little beside the true ones
        all.add(&Box3 { low: near.map(|x| x - 1.0), high: near.map(|x| x + 1.0) });
    }
    all
}

/// The points where lines cross between their ends.
fn crossings(
    places: &mut Places,
    triangles: &[Triangle],
    plane: &Plane,
    flat: Flat,
    lines: &[Line],
    points: &mut Vec<u32>,
) {
    let tree = Tree::new(lines.iter().map(|line| surround(places, &line.ends)).collect());
    for (i, j) in tree.pairs() {
        let (one, two) = (lines[i as usize], lines[j as usize]);
        let ([a, b], [c, d]) = (one.ends, two.ends);
        if a == b || c == d || [c, d].contains(&a) || [c, d].contains(&b) {
            continue;
        }
        let apart = |[a, b]: [u32; 2], [c, d]: [u32; 2]| {
            let (p, q) = (places.turn(flat, [a, b, c]), places.turn(flat, [a, b, d]));
            p == Equal || q == Equal || p == q
        };
        if apart([a, b], [c, d]) || apart([c, d], [a, b]) {
            continue;
        }
        let plane_of = |t: u32| &triangles[t as usize].plane;
        let sides = |[a, b]: [u32; 2]| Some([places.whole(a)?, places.whole(b)?]);
        let at = match (one.from, two.from) {
            (Origin::Crossing(p), Origin::Crossing(q)) => places.on_planes([plane, plane_of(p), plane_of(q)]),
            (Origin::Side, Origin::Crossing(q)) => sides([a, b]).and_then(|[a, b]| places.on_plane(a, b, plane_of(q))),
            (Origin::Crossing(p), Origin::Side) => sides([c, d]).and_then(|[c, d]| places.on_plane(c, d, plane_of(p))),
            (Origin::Side, Origin::Side) => {
                sides([a, b]).zip(sides([c, d])).and_then(|(one, two)| places.on_line(one, two, flat))
            }
        };
        points.extend(at);
    }
}

/// The lines between neighbouring points on them, each once.
fn divided(places: &Places, flat: Flat, lines: &[Line], points: &[u32]) -> Vec<[u32; 2]> {
    let boxes: Vec<Box3> = points.iter().map(|&p| surround(places, &[p])).collect();
    let tree = Tree::new(boxes);
    let mut known = HashSet::new();
    let mut short = Vec::new();
    for &Line { ends: [a, b], .. } in lines {
        if a == b {
            continue;
        }
        let axis = if places.order(a, b, flat.u) == Equal { flat.v } else { flat.u };
        let (low, high) = if places.order(a, b, axis).is_lt() { (a, b) } else { (b, a) };
        let mut on = vec![low, high];
        tree.each(&surround(places, &[a, b]), |i| {
            let p = points[i as usize];
            if p != a
                && p != b
                && places.turn(flat, [a, b, p]) == Equal
                && places.order(low, p, axis).is_lt()
                && places.order(p, high, axis).is_lt()
            {
                on.push(p);
            }
            true
        });
        on.sort_by(|&p, &q| places.order(p, q, axis));
        for pair in on.windows(2) {
            let ends = [pair[0].min(pair[1]), pair[0].max(pair[1])];
            if known.insert(ends) {
                short.push(ends);
            }
        }
    }
    short
}

/// A triangle far around the points, in steps of the grid. Its corners are no points of the region.
fn frame(places: &mut Places, flat: Flat, points: &[u32]) -> [u32; 3] {
    let around = surround(places, points);
    let middle = |k: usize| (around.low[k] / 2.0 + around.high[k] / 2.0) as i64;
    let wide = (around.high[flat.u] - around.low[flat.u]).max(around.high[flat.v] - around.low[flat.v]);
    let far = 4 * (wide as i64 + 8);
    // The third number says that they are none of the points, whatever lies at the same place
    let mut corner = |u: i64, v: i64| {
        let mut whole = [0; 3];
        whole[flat.u] = middle(flat.u) + u;
        whole[flat.v] = middle(flat.v) + v;
        whole[3 - flat.u - flat.v] = 1 << 48;
        places.corner(whole)
    };
    [corner(-far, -far), corner(far, -far), corner(0, far)]
}
