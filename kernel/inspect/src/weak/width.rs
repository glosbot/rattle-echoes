// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How wide a face is, and how near its borders come to each other. Both work on exact edges.

use geom::Segment;
use num::Vec3;

/// A face is long when its border says that it is at least this many times as long as wide.
pub const LONG: f64 = 10.0;
/// Places on an edge from which distances are measured.
const PLACES: usize = 33;

/// The width of a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceWidth {
    /// Twice the area over the length of the whole border, in millimetres. Infinite for a face without a border.
    pub mean: f64,
    /// Outer border squared over four areas: about length over width for a long face, about 3 to 4 for a round or square
    /// one, 0 for a face without a border.
    pub slender: f64,
    /// The width that counts: `mean`, or for a long face the largest distance from its longest edge to the others.
    pub width: f64,
}

/// An edge of a face with its corners.
#[derive(Clone)]
pub(crate) struct Rim<'a> {
    pub edge: u32,
    pub curve: &'a Segment,
    pub length: f64,
    pub corners: Option<[u32; 2]>,
    pub outer: bool,
}

/// The width of a face of this area and border. `rims` are all edges of its loops.
pub(crate) fn width(area: f64, rims: &[Rim]) -> FaceWidth {
    let whole: f64 = rims.iter().map(|rim| rim.length).sum();
    if whole <= 0.0 || area <= 0.0 {
        let mean = if whole > 0.0 { 0.0 } else { f64::INFINITY };
        return FaceWidth { mean, slender: 0.0, width: mean };
    }
    let outer: f64 = rims.iter().filter(|rim| rim.outer).map(|rim| rim.length).sum();
    let mean = 2.0 * area / whole;
    let slender = outer * outer / (4.0 * area);
    let width = if slender > LONG { widest(rims).unwrap_or(mean) } else { mean };
    FaceWidth { mean, slender, width }
}

/// The largest distance from places on the longest edge (its middle four fifths) to the other edges. Neighbours of
/// that edge are left out where there are other edges. `None` for a face with one edge.
pub(crate) fn widest(rims: &[Rim]) -> Option<f64> {
    let long = rims.iter().max_by(|a, b| a.length.total_cmp(&b.length))?;
    let others: Vec<&Rim> = rims.iter().filter(|rim| rim.edge != long.edge).collect();
    if others.is_empty() {
        return None;
    }
    let far: Vec<&Rim> = others.iter().copied().filter(|rim| !share(long, rim)).collect();
    let others = if far.is_empty() { others } else { far };
    let mut most: f64 = 0.0;
    for i in 0..PLACES {
        let part = 0.1 + 0.8 * i as f64 / (PLACES - 1) as f64;
        let p = long.curve.curve.point(long.curve.start + (long.curve.end - long.curve.start) * part);
        let near = others.iter().map(|rim| away(rim.curve, p).1).fold(f64::INFINITY, f64::min);
        most = most.max(near);
    }
    Some(most)
}

fn share(a: &Rim, b: &Rim) -> bool {
    match (a.corners, b.corners) {
        (Some(a), Some(b)) => a.iter().any(|corner| b.contains(corner)),
        _ => false,
    }
}

/// The nearest place of a piece of a curve, and how far it is.
pub(crate) fn away(curve: &Segment, p: Vec3) -> (Vec3, f64) {
    let foot = curve.curve.point(curve.nearest(p));
    (foot, (foot - p).length())
}

/// The smallest distance between two pieces of curves, and the middle of the two places. Good to the part of the curve
/// between two of `PLACES` places.
pub(crate) fn apart(a: &Segment, b: &Segment) -> (f64, Vec3) {
    let mut best = (f64::INFINITY, Vec3::ZERO);
    for (one, two) in [(a, b), (b, a)] {
        for i in 0..PLACES {
            let part = i as f64 / (PLACES - 1) as f64;
            let p = one.curve.point(one.start + (one.end - one.start) * part);
            let (q, far) = away(two, p);
            if far < best.0 {
                best = (far, (p + q) * 0.5);
            }
        }
    }
    // Back and forth between the two curves, from the best place, until it stays.
    let mut p = best.1;
    for _ in 0..40 {
        let (q, _) = away(a, p);
        let (r, far) = away(b, q);
        if far < best.0 {
            best = (far, (q + r) * 0.5);
        }
        p = r;
    }
    best
}

/// Corners that are joined by edges shorter than `near` count as one: the number that stands for each corner.
pub(crate) fn one_corner(count: usize, short: &[[u32; 2]]) -> Vec<u32> {
    let mut group: Vec<u32> = (0..count as u32).collect();
    fn top(group: &mut [u32], mut i: u32) -> u32 {
        while group[i as usize] != i {
            group[i as usize] = group[group[i as usize] as usize];
            i = group[i as usize];
        }
        i
    }
    for [a, b] in short {
        let (a, b) = (top(&mut group, *a), top(&mut group, *b));
        group[a as usize] = b;
    }
    (0..count as u32).map(|i| top(&mut group, i)).collect()
}

/// Every pair of edges of one face that are no neighbours and come nearer than `near`, with their numbers, distance and
/// place. `corner` maps each corner to the one that stands for it.
pub(crate) fn near_pairs(rims: &[Rim], corner: &[u32], near: f64) -> Vec<(u32, u32, f64, Vec3)> {
    let mut found = Vec::new();
    let boxes: Vec<(Vec3, Vec3)> = rims.iter().map(|rim| around(rim.curve)).collect();
    let stand = |c: u32| corner.get(c as usize).copied().unwrap_or(c);
    for (i, a) in rims.iter().enumerate() {
        for (j, b) in rims.iter().enumerate().skip(i + 1) {
            if a.edge == b.edge || !meet(boxes[i], boxes[j], near) {
                continue;
            }
            if let (Some(c), Some(d)) = (a.corners, b.corners)
                && c.iter().any(|&c| d.iter().any(|&d| stand(c) == stand(d)))
            {
                continue;
            }
            let (far, place) = apart(a.curve, b.curve);
            if far < near {
                found.push((a.edge, b.edge, far, place));
            }
        }
    }
    found
}

/// A box around a piece of a curve, from places on it, widened by what a curve can leave between them.
fn around(curve: &Segment) -> (Vec3, Vec3) {
    let mut low = curve.start_point();
    let mut high = low;
    let mut last = low;
    let mut step: f64 = 0.0;
    for i in 1..PLACES {
        let p = curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / (PLACES - 1) as f64);
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
        step = step.max((p - last).length());
        last = p;
    }
    let more = Vec3::new(step, step, step) * 0.25;
    (low - more, high + more)
}

fn meet(a: (Vec3, Vec3), b: (Vec3, Vec3), room: f64) -> bool {
    a.0.x <= b.1.x + room
        && b.0.x <= a.1.x + room
        && a.0.y <= b.1.y + room
        && b.0.y <= a.1.y + room
        && a.0.z <= b.1.z + room
        && b.0.z <= a.1.z + room
}

/// The smallest distance of a curve to itself where the two places are far apart along it: places whose way along the
/// curve is more than twice their distance apart. Only for splines; a line, circle or ellipse does not come back.
pub(crate) fn own_nearness(curve: &Segment, near: f64) -> Option<(f64, Vec3)> {
    let geom::Curve::Spline(_) = curve.curve else { return None };
    const STEPS: usize = 400;
    let at = |i: usize| curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / STEPS as f64);
    let points: Vec<Vec3> = (0..=STEPS).map(at).collect();
    let mut way = vec![0.0];
    for pair in points.windows(2) {
        way.push(way[way.len() - 1] + (pair[1] - pair[0]).length());
    }
    let whole = way[STEPS];
    let closed = (points[0] - points[STEPS]).length() < near;
    let mut best: Option<(f64, usize, usize)> = None;
    for i in 0..STEPS {
        for j in i + 2..STEPS {
            let mut along = way[j] - way[i + 1];
            if closed {
                along = along.min(whole - way[j + 1] + way[i]);
            }
            // Between two segments of the line through the places.
            let (far, _) = segments([points[i], points[i + 1]], [points[j], points[j + 1]]);
            if far < 2.0 * near && along > 3.0 * near && best.is_none_or(|(least, ..)| far < least) {
                best = Some((far, i, j));
            }
        }
    }
    // The line through the places cuts corners: the curve itself around the two places says how near it is.
    let (_, i, j) = best?;
    let part = |i: usize| {
        let t = |k: usize| curve.start + (curve.end - curve.start) * k as f64 / STEPS as f64;
        Segment { curve: curve.curve.clone(), start: t(i), end: t(i + 1) }
    };
    Some(apart(&part(i), &part(j))).filter(|(far, _)| *far < near)
}

/// The nearest distance between two straight pieces, and the middle of the places.
fn segments([a, b]: [Vec3; 2], [c, d]: [Vec3; 2]) -> (f64, Vec3) {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let below = uu * vv - uv * uv;
    let mut s = if below > 1e-12 * uu * vv { ((uv * vw - vv * uw) / below).clamp(0.0, 1.0) } else { 0.0 };
    let t = if vv > 0.0 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
    if uu > 0.0 {
        s = ((uv * t - uw) / uu).clamp(0.0, 1.0);
    }
    let (p, q) = (a + u * s, c + v * t);
    ((p - q).length(), (p + q) * 0.5)
}
