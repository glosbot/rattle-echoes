// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two triangles: how far apart they are, where they pass through each other, and whether neighbours are folded.

use num::Vec3;

/// A triangle whose height is below this, in millimetres, covers nothing that its neighbours do not.
const THIN: f64 = 1e-9;
/// Heights up to this, in millimetres, count as none where neighbours lie on each other.
const FLAT: f64 = 1e-6;

#[derive(Clone, Copy)]
pub(super) struct Triangle {
    pub corners: [Vec3; 3],
    /// Of length 1, or zero for a sliver.
    pub normal: Vec3,
}

/// The nearest places of two triangles.
pub(super) struct Gap {
    pub distance: f64,
    pub on_one: Vec3,
    pub on_two: Vec3,
}

impl Triangle {
    pub fn new(corners: [Vec3; 3]) -> Triangle {
        let [a, b, c] = corners;
        let cross = (b - a).cross(c - a);
        let long = (b - a).length().max((c - b).length()).max((a - c).length());
        let normal = if cross.length() > THIN * long { cross.unit().unwrap_or(Vec3::ZERO) } else { Vec3::ZERO };
        Triangle { corners, normal }
    }

    pub fn is_sliver(&self) -> bool {
        self.normal == Vec3::ZERO
    }

    /// The side from corner `i` to the next one.
    pub fn side(&self, i: usize) -> (Vec3, Vec3) {
        (self.corners[i % 3], self.corners[(i + 1) % 3])
    }

    pub fn middle(&self) -> Vec3 {
        let [a, b, c] = self.corners;
        (a + b + c) * (1.0 / 3.0)
    }

    /// Of a place over the plane, positive on the side of the normal.
    pub fn height(&self, p: Vec3) -> f64 {
        (p - self.corners[0]).dot(self.normal)
    }

    /// Whether the other one lies further than `margin` to one side of the plane of this one.
    pub fn separated(&self, other: &Triangle, margin: f64) -> bool {
        let [a, b, c] = other.corners.map(|p| self.height(p));
        a.min(b).min(c) > margin || a.max(b).max(c) < -margin
    }

    /// How far inside of one side a place lies that is projected onto its plane; negative outside.
    pub fn inside_of(&self, i: usize, p: Vec3) -> f64 {
        let (a, b) = self.side(i);
        let inwards = self.normal.cross(b - a);
        (p - a).dot(inwards) / inwards.length()
    }

    /// The same for all sides.
    pub fn inside(&self, p: Vec3) -> f64 {
        self.inside_of(0, p).min(self.inside_of(1, p)).min(self.inside_of(2, p))
    }

    /// Whether both lie in one plane, within `near`.
    pub fn level(&self, other: &Triangle, near: f64) -> bool {
        let on = |one: &Triangle, two: &Triangle| two.corners.iter().all(|p| one.height(*p).abs() <= near);
        on(self, other) && on(other, self)
    }

    /// The nearest place of the triangle.
    pub fn nearest(&self, p: Vec3) -> Vec3 {
        if !self.is_sliver() && self.inside(p) >= 0.0 {
            return p - self.normal * self.height(p);
        }
        let near = |i: usize| {
            let (a, b) = self.side(i);
            on_side(p, a, b)
        };
        let closer = |a: Vec3, b: Vec3| if (b - p).length() < (a - p).length() { b } else { a };
        closer(closer(near(0), near(1)), near(2))
    }

    pub fn distance(&self, p: Vec3) -> f64 {
        (self.nearest(p) - p).length()
    }

    /// Where the way from a to b goes through the triangle, or touches it.
    pub fn pierced(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        let (from, to) = (self.height(a), self.height(b));
        if from * to > 0.0 || from == to {
            return None;
        }
        let at = a + (b - a) * (from / (from - to));
        (self.inside(at) >= 0.0).then_some(at)
    }

    pub fn gap(&self, other: &Triangle) -> Gap {
        let mut best = Gap { distance: f64::INFINITY, on_one: Vec3::ZERO, on_two: Vec3::ZERO };
        let mut keep = |on_one: Vec3, on_two: Vec3| {
            let distance = (on_two - on_one).length();
            if distance < best.distance {
                best = Gap { distance, on_one, on_two };
            }
        };
        for i in 0..3 {
            let ((a, b), (c, d)) = (self.side(i), other.side(i));
            if let Some(at) = other.pierced(a, b) {
                keep(at, at);
            }
            if let Some(at) = self.pierced(c, d) {
                keep(at, at);
            }
            keep(a, other.nearest(a));
            keep(self.nearest(c), c);
            for k in 0..3 {
                let (from, to) = other.side(k);
                let (on_one, on_two) = between(a, b, from, to);
                keep(on_one, on_two);
            }
        }
        best
    }

    /// The part of this one that lies over the other when both are seen along the normal of this one: its middle, and
    /// by how much at least the two have to be moved apart to end that. `None` when they do not lie over each other.
    pub fn covered(&self, other: &Triangle) -> Option<(Vec3, f64)> {
        let flat = other.corners.map(|p| p - self.normal * self.height(p));
        let mut part: Vec<Vec3> = flat.to_vec();
        for i in 0..3 {
            let (a, b) = self.side(i);
            let inwards = self.normal.cross(b - a);
            let mut next = Vec::with_capacity(part.len() + 1);
            for k in 0..part.len() {
                let (p, q) = (part[k], part[(k + 1) % part.len()]);
                let (one, two) = ((p - a).dot(inwards), (q - a).dot(inwards));
                if one >= 0.0 {
                    next.push(p);
                }
                if one * two < 0.0 {
                    next.push(p + (q - p) * (one / (one - two)));
                }
            }
            part = next;
        }
        let first = *part.first()?;
        let middle = part.iter().fold(Vec3::ZERO, |sum, &p| sum + (p - first)) * (1.0 / part.len() as f64) + first;
        let mut depth = f64::INFINITY;
        for sides in [self.corners, flat] {
            for i in 0..3 {
                let Some(across) = self.normal.cross(sides[(i + 1) % 3] - sides[i]).unit() else { continue };
                let range = |corners: [Vec3; 3]| {
                    let [a, b, c] = corners.map(|p| (p - sides[0]).dot(across));
                    [a.min(b).min(c), a.max(b).max(c)]
                };
                let (one, two) = (range(self.corners), range(flat));
                depth = depth.min(one[1].min(two[1]) - one[0].max(two[0]));
            }
        }
        Some((middle, depth))
    }
}

/// The line that two triangles have in common: its ends, where the sides of the one meet the other within `near`.
/// Twice the same place where they only have a point in common, and where they lie in one plane.
pub(super) fn common(one: &Triangle, two: &Triangle, near: f64) -> Option<[Vec3; 2]> {
    let mut ends: Vec<Vec3> = Vec::new();
    for i in 0..3 {
        let ((a, b), (c, d)) = (one.side(i), two.side(i));
        ends.extend(two.pierced(a, b));
        ends.extend(one.pierced(c, d));
        ends.extend(Some(a).filter(|a| (two.nearest(*a) - *a).length() <= near));
        ends.extend(Some(c).filter(|c| (one.nearest(*c) - *c).length() <= near));
        for k in 0..3 {
            let (from, to) = two.side(k);
            let (p, q) = between(a, b, from, to);
            ends.extend(((p - q).length() <= near).then_some(p));
        }
    }
    let first = *ends.first()?;
    if one.normal.cross(two.normal).length() < 1e-6 {
        return Some([first, first]);
    }
    let mut line = [first, first];
    for (i, &a) in ends.iter().enumerate() {
        for &b in &ends[i + 1..] {
            if (b - a).length() > (line[1] - line[0]).length() {
                line = [a, b];
            }
        }
    }
    Some(line)
}

/// Whether two triangles that meet pass through each other: the middle of their common line lies so far inside of both
/// that each reaches further than `depth` to the two sides of the other.
pub(super) fn through(one: &Triangle, two: &Triangle, depth: f64) -> bool {
    let steep = one.normal.cross(two.normal).length();
    if steep < 1e-3 {
        return false;
    }
    let mut ends: Vec<Vec3> = Vec::with_capacity(4);
    for i in 0..3 {
        let ((a, b), (c, d)) = (one.side(i), two.side(i));
        ends.extend(two.pierced(a, b));
        ends.extend(one.pierced(c, d));
    }
    let mut line: Option<(f64, Vec3)> = None;
    for (i, &a) in ends.iter().enumerate() {
        for &b in &ends[i + 1..] {
            if line.is_none_or(|(long, _)| (b - a).length() > long) {
                line = Some(((b - a).length(), (a + b) * 0.5));
            }
        }
    }
    let far = depth / steep;
    line.is_some_and(|(_, middle)| one.inside(middle) > far && two.inside(middle) > far)
}

/// Neighbours with one common corner, which has the number `corners` in each: one goes through the other by more than
/// `margin`. The answer is the line from the corner on.
pub(super) fn folded_at(one: &Triangle, two: &Triangle, corners: [usize; 2], margin: f64) -> Option<[Vec3; 2]> {
    let through = |a: &Triangle, b: &Triangle, corner: usize| {
        let (p, q) = a.side(corner + 1);
        let (from, to) = (b.height(p), b.height(q));
        if from.min(to) >= -margin || from.max(to) <= margin {
            return None;
        }
        let at = b.pierced(p, q).filter(|&at| b.inside(at) > margin)?;
        Some([a.corners[corner], at])
    };
    through(one, two, corners[0]).or_else(|| through(two, one, corners[1]))
}

/// Neighbours of one face with a common side, given by the number of the third corner in each: one lies on the other,
/// so the face turns back there. `margin` is the least height of both, and the most that one lies above the other: at a
/// sharp edge inside a face, such as the back end of a wing, the two only meet.
pub(super) fn folded_along(one: &Triangle, two: &Triangle, [own, other]: [usize; 2], margin: f64) -> Option<[Vec3; 2]> {
    let (from, to) = one.side(own + 1);
    let along = (to - from).unit()?;
    let across = |p: Vec3| (p - from) - along * (p - from).dot(along);
    let (p, q) = (across(one.corners[own]), across(two.corners[other]));
    let back = p.dot(q) > 0.0 && one.normal.dot(two.normal) < -0.5;
    let deep = p.length().min(q.length()) > margin.max(FLAT);
    let high = one.height(two.corners[other]).abs().min(two.height(one.corners[own]).abs());
    let lies = high <= margin.min(0.05 * p.length().min(q.length()));
    (back && deep && lies).then_some([from, to])
}

/// The nearest place of the side from a to b.
pub(super) fn on_side(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let along = b - a;
    let long = along.dot(along);
    if long > 0.0 { a + along * ((p - a).dot(along) / long).clamp(0.0, 1.0) } else { a }
}

/// The nearest places of the sides from a to b and from c to d.
fn between(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> (Vec3, Vec3) {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let det = uu * vv - uv * uv;
    let s = if det > 1e-12 * uu * vv { ((uv * vw - vv * uw) / det).clamp(0.0, 1.0) } else { 0.0 };
    let t = if vv > 0.0 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
    let s = if uu > 0.0 { ((uv * t - uw) / uu).clamp(0.0, 1.0) } else { 0.0 };
    (a + u * s, c + v * t)
}
