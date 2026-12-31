// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two triangles: how far apart they are, and whether they pass through each other or lie on each other.

use super::Meeting;
use num::Vec3;

/// A triangle whose height is below this, in millimetres, covers nothing that its neighbours do not.
const THIN: f64 = 1e-9;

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

    pub fn is_flat_sliver(&self) -> bool {
        self.normal == Vec3::ZERO
    }

    pub fn middle(&self) -> Vec3 {
        let [a, b, c] = self.corners;
        (a + b + c) * (1.0 / 3.0)
    }

    /// Positive on the side of the normal.
    pub fn height(&self, p: Vec3) -> f64 {
        (p - self.corners[0]).dot(self.normal)
    }

    /// The least and the greatest height of the corners of another.
    fn heights(&self, other: &Triangle) -> [f64; 2] {
        let [a, b, c] = other.corners.map(|p| self.height(p));
        [a.min(b).min(c), a.max(b).max(c)]
    }

    /// Whether the other one lies further than `margin` to one side of the plane of this one.
    pub fn separated(&self, other: &Triangle, margin: f64) -> bool {
        let [least, most] = self.heights(other);
        least > margin || most < -margin
    }

    /// Whether the other one lies further than `margin` beyond one of the sides of this one. Neighbours a step apart on one
    /// wall lie in nearly the same plane, and this tells them apart in much less time than `gap`.
    pub fn is_beyond(&self, other: &Triangle, margin: f64) -> bool {
        (0..3).any(|i| {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % 3]);
            let inwards = self.normal.cross(b - a);
            let least = margin * inwards.dot(inwards).sqrt();
            other.corners.iter().all(|&p| (p - a).dot(inwards) < -least)
        })
    }

    /// How far inside of its sides a place lies that is projected onto its plane; negative outside.
    pub fn inside(&self, p: Vec3) -> f64 {
        (0..3)
            .map(|i| {
                let (a, b) = (self.corners[i], self.corners[(i + 1) % 3]);
                let inwards = self.normal.cross(b - a);
                (p - a).dot(inwards) / inwards.length()
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// The nearest place of the triangle.
    pub fn nearest(&self, p: Vec3) -> Vec3 {
        if self.inside(p) >= 0.0 {
            return p - self.normal * self.height(p);
        }
        let sides = (0..3).map(|i| on_segment(p, self.corners[i], self.corners[(i + 1) % 3]));
        let square = |q: &Vec3| (*q - p).dot(*q - p);
        sides.min_by(|a, b| square(a).total_cmp(&square(b))).unwrap_or(p)
    }

    pub fn distance(&self, p: Vec3) -> f64 {
        if self.is_flat_sliver() {
            let sides = (0..3).map(|i| on_segment(p, self.corners[i], self.corners[(i + 1) % 3]));
            return sides.map(|q| (q - p).length()).fold(f64::INFINITY, f64::min);
        }
        (self.nearest(p) - p).length()
    }

    /// Where the segment from a to b goes through the triangle.
    fn pierced(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        let (from, to) = (self.height(a), self.height(b));
        if from * to > 0.0 || from == to {
            return None;
        }
        let at = a + (b - a) * (from / (from - to));
        (self.inside(at) >= 0.0).then_some(at)
    }

    pub fn gap(&self, other: &Triangle) -> Gap {
        let mut best = Gap { distance: f64::INFINITY, on_one: Vec3::ZERO, on_two: Vec3::ZERO };
        // Squares tell which one is the least, and take a tenth of the time of lengths
        let mut least = f64::INFINITY;
        let mut keep = |on_one: Vec3, on_two: Vec3| {
            let square = (on_two - on_one).dot(on_two - on_one);
            if square < least {
                least = square;
                best = Gap { on_one, on_two, ..best };
            }
        };
        for i in 0..3 {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % 3]);
            let (c, d) = (other.corners[i], other.corners[(i + 1) % 3]);
            if let Some(at) = other.pierced(a, b) {
                keep(at, at);
            }
            if let Some(at) = self.pierced(c, d) {
                keep(at, at);
            }
            keep(a, other.nearest(a));
            keep(self.nearest(c), c);
            for k in 0..3 {
                let (on_one, on_two) = between(a, b, other.corners[k], other.corners[(k + 1) % 3]);
                keep(on_one, on_two);
            }
        }
        best.distance = (best.on_two - best.on_one).length();
        best
    }

    /// The part of this one that lies over the other when both are seen along the normal of this one: its middle, and
    /// by how much at least the two have to be moved apart to end that. `None` when they do not lie over each other.
    pub fn covered(&self, other: &Triangle) -> Option<(Vec3, f64)> {
        let flat = other.corners.map(|p| p - self.normal * self.height(p));
        let mut part: Vec<Vec3> = flat.to_vec();
        for i in 0..3 {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % 3]);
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
        if part.is_empty() {
            return None;
        }
        let middle = part.iter().fold(Vec3::ZERO, |sum, &p| sum + (p - part[0])) * (1.0 / part.len() as f64) + part[0];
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

/// Whether two triangles that meet pass through each other: the middle of their common line lies so far inside of both
/// that each reaches further than `depth` to the two sides of the other.
pub(super) fn through(one: &Triangle, two: &Triangle, depth: f64) -> Option<Vec3> {
    let steep = one.normal.cross(two.normal).length();
    if steep < 1e-3 {
        return None;
    }
    let mut ends: Vec<Vec3> = Vec::new();
    for i in 0..3 {
        ends.extend(two.pierced(one.corners[i], one.corners[(i + 1) % 3]));
        ends.extend(one.pierced(two.corners[i], two.corners[(i + 1) % 3]));
    }
    let mut line: Option<(f64, Vec3)> = None;
    for (i, &a) in ends.iter().enumerate() {
        for &b in &ends[i + 1..] {
            if line.is_none_or(|(long, _)| (b - a).length() > long) {
                line = Some(((b - a).length(), (a + b) * 0.5));
            }
        }
    }
    let middle = line?.1;
    let far = depth / steep;
    (one.inside(middle) > far && two.inside(middle) > far).then_some(middle)
}

/// Two triangles of planes that are no further apart than `tolerance`.
pub(super) fn flat(one: &Triangle, two: &Triangle, gap: &Gap, tolerance: f64) -> Meeting {
    let at = (gap.on_one + gap.on_two) * 0.5;
    if let Some(at) = through(one, two, tolerance) {
        return Meeting { at, crosses: true };
    }
    let in_plane = |a: &Triangle, b: &Triangle| a.heights(b).iter().all(|h| h.abs() <= tolerance);
    if in_plane(one, two)
        && one.normal.dot(two.normal) > 0.0
        && let Some((middle, depth)) = one.covered(two)
        && depth > tolerance
    {
        return Meeting { at: middle, crosses: true };
    }
    Meeting { at, crosses: false }
}

/// Neighbours, which have the corners `shared` in common: where they are folded onto each other, or one goes through
/// the other by more than `margin`.
pub(super) fn folded(one: &Triangle, two: &Triangle, shared: &[[usize; 2]], margin: f64) -> Option<Vec3> {
    match shared {
        [a, b] => {
            let (own, other) = (3 - a[0] - b[0], 3 - a[1] - b[1]);
            // Off the plane of the other they cannot lie on each other
            if one.height(two.corners[other]).abs() > TOUCH_FOLD {
                return None;
            }
            let (from, to) = (one.corners[a[0]], one.corners[b[0]]);
            let along = (to - from).unit()?;
            let across = |p: Vec3| (p - from) - along * (p - from).dot(along);
            let (p, q) = (across(one.corners[own]), across(two.corners[other]));
            // On one plane and to the same side of the common edge
            (p.dot(q) > 0.0 && p.length().min(q.length()) > margin).then(|| (from + to) * 0.5)
        }
        [only] => {
            let through = |a: &Triangle, b: &Triangle, corner: usize| {
                let (p, q) = (a.corners[(corner + 1) % 3], a.corners[(corner + 2) % 3]);
                let (from, to) = (b.height(p), b.height(q));
                if from.min(to) >= -margin || from.max(to) <= margin {
                    return None;
                }
                b.pierced(p, q).filter(|&at| b.inside(at) > margin)
            };
            through(one, two, only[0]).or_else(|| through(two, one, only[1]))
        }
        // The same three corners: the two sides of one triangle
        _ => Some(one.middle()),
    }
}

/// Heights up to this count as none where neighbours are folded, in millimetres.
const TOUCH_FOLD: f64 = 1e-6;

fn on_segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let along = b - a;
    let long = along.dot(along);
    if long > 0.0 { a + along * ((p - a).dot(along) / long).clamp(0.0, 1.0) } else { a }
}

/// The nearest places of the segments from a to b and from c to d.
fn between(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> (Vec3, Vec3) {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let det = uu * vv - uv * uv;
    let s = if det > 1e-12 * uu * vv { ((uv * vw - vv * uw) / det).clamp(0.0, 1.0) } else { 0.0 };
    let t = if vv > 0.0 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
    let s = if uu > 0.0 { ((uv * t - uw) / uu).clamp(0.0, 1.0) } else { 0.0 };
    (a + u * s, c + v * t)
}
