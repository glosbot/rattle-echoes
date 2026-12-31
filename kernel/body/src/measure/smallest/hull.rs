// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The convex hull of points in space, by quickhull (Barber, Dobkin, Huhdanpaa 1996) with exact signs.

use num::{Error, Result, Vec3, side_of_plane};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// The hull of some points, by their numbers.
pub(super) struct Hull {
    /// The points that are corners of it, in rising order. For points on one line or in one plane: its ends or rim.
    pub corners: Vec<usize>,
    /// Its triangles, counter-clockwise from outside. Empty when the points lie in one plane.
    pub faces: Vec<[usize; 3]>,
}

struct Face {
    corners: [usize; 3],
    /// The face across the side from corner k to the next one.
    across: [usize; 3],
    /// The points that lie outside of this face and belong to no other list.
    outside: Vec<usize>,
    gone: bool,
}

fn above(points: &[Vec3], f: [usize; 3], p: usize) -> bool {
    side_of_plane(points[f[0]], points[f[1]], points[f[2]], points[p]) == Ordering::Greater
}

/// The point that is farthest by `measure`, the first of equal ones.
fn farthest(points: &[Vec3], measure: impl Fn(Vec3) -> f64) -> usize {
    let mut best = (0, f64::NEG_INFINITY);
    for (i, &p) in points.iter().enumerate() {
        let value = measure(p);
        if value > best.1 {
            best = (i, value);
        }
    }
    best.0
}

/// The corners and faces of the hull of the points; there is at least one. The points are finite.
pub(super) fn hull(points: &[Vec3]) -> Result<Hull> {
    let a = farthest(points, |p| -p.x);
    let b = farthest(points, |p| (p - points[a]).length());
    let along = points[b] - points[a];
    if along.length() == 0.0 {
        return Ok(Hull { corners: vec![a], faces: Vec::new() });
    }
    let c = farthest(points, |p| along.cross(p - points[a]).length());
    let normal = along.cross(points[c] - points[a]);
    let mut d = farthest(points, |p| normal.dot(p - points[a]).abs());
    let side = |d: usize| side_of_plane(points[a], points[b], points[c], points[d]);
    if side(d) == Ordering::Equal {
        // The sizes may have been rounded away: any point off the plane will do.
        d = (0..points.len()).find(|&d| side(d) != Ordering::Equal).unwrap_or(d);
    }
    if side(d) == Ordering::Equal {
        return Ok(Hull { corners: flat(points, a, b, c), faces: Vec::new() });
    }
    // The first tetrahedron, with every face turned away from the fourth point.
    let (b, c) = if side(d) == Ordering::Greater { (c, b) } else { (b, c) };
    let mut faces: Vec<Face> = [[a, b, c], [a, d, b], [b, d, c], [c, d, a]]
        .map(|corners| Face { corners, across: [0; 3], outside: Vec::new(), gone: false })
        .into();
    let across = [[1, 2, 3], [3, 2, 0], [1, 3, 0], [2, 1, 0]];
    for (face, across) in faces.iter_mut().zip(across) {
        face.across = across;
    }
    for p in 0..points.len() {
        if let Some(face) = faces.iter_mut().find(|face| above(points, face.corners, p)) {
            face.outside.push(p);
        }
    }
    let mut waiting: Vec<usize> = vec![0, 1, 2, 3];
    // Every step makes one point a corner, so there are at most as many as points.
    let mut left = points.len() + 4;
    while let Some(number) = waiting.pop() {
        if faces[number].gone || faces[number].outside.is_empty() {
            continue;
        }
        left = left.checked_sub(1).ok_or_else(|| Error::broken("the convex hull does not come to an end"))?;
        let [p0, p1, p2] = faces[number].corners.map(|i| points[i]);
        let out = (p1 - p0).cross(p2 - p0);
        let mut apex = (faces[number].outside[0], f64::NEG_INFINITY);
        for &p in &faces[number].outside {
            let height = out.dot(points[p] - p0);
            if height > apex.1 {
                apex = (p, height);
            }
        }
        let apex = apex.0;
        // All faces that the apex sees, and the rim around them.
        let mut seen = vec![number];
        let mut mark = BTreeMap::new();
        mark.insert(number, true);
        let mut rim = Vec::new();
        let mut at = 0;
        while at < seen.len() {
            let face = seen[at];
            at += 1;
            for k in 0..3 {
                let other = faces[face].across[k];
                let visible = *mark.entry(other).or_insert_with(|| {
                    let visible = above(points, faces[other].corners, apex);
                    if visible {
                        seen.push(other);
                    }
                    visible
                });
                if !visible {
                    rim.push((faces[face].corners[k], faces[face].corners[(k + 1) % 3], other));
                }
            }
        }
        let mut orphans = Vec::new();
        for &face in &seen {
            faces[face].gone = true;
            orphans.append(&mut faces[face].outside);
        }
        let first = faces.len();
        let starts: BTreeMap<usize, usize> = rim.iter().enumerate().map(|(i, r)| (r.0, first + i)).collect();
        let ends: BTreeMap<usize, usize> = rim.iter().enumerate().map(|(i, r)| (r.1, first + i)).collect();
        for &(from, to, other) in &rim {
            let (Some(&next), Some(&before)) = (starts.get(&to), ends.get(&from)) else {
                return Err(Error::broken("the rim of a hull face is not closed"));
            };
            let new = faces.len();
            for k in 0..3 {
                if faces[other].corners[k] == to && faces[other].corners[(k + 1) % 3] == from {
                    faces[other].across[k] = new;
                }
            }
            let across = [other, next, before];
            faces.push(Face { corners: [from, to, apex], across, outside: Vec::new(), gone: false });
        }
        for p in orphans {
            if p != apex
                && let Some(face) = faces[first..].iter_mut().find(|face| above(points, face.corners, p))
            {
                face.outside.push(p);
            }
        }
        waiting.extend(first..faces.len());
    }
    let faces: Vec<[usize; 3]> = faces.iter().filter(|face| !face.gone).map(|face| face.corners).collect();
    let mut corners: Vec<usize> = faces.iter().flatten().copied().collect();
    corners.sort_unstable();
    corners.dedup();
    Ok(Hull { corners, faces })
}

/// The rim of points that lie in the plane through a, b and c, or on the line through a and b.
fn flat(points: &[Vec3], a: usize, b: usize, c: usize) -> Vec<usize> {
    let x = (points[b] - points[a]).unit().unwrap_or(Vec3::X);
    let y = (points[c] - points[a]) - x * x.dot(points[c] - points[a]);
    let Some(y) = y.unit().filter(|_| y.length() > 1e-9 * (points[b] - points[a]).length()) else {
        return vec![a, b];
    };
    let flat: Vec<num::Vec2> =
        points.iter().map(|&p| num::Vec2::new(x.dot(p - points[a]), y.dot(p - points[a]))).collect();
    let mut corners = super::flat::rim(&flat);
    corners.sort_unstable();
    corners
}
