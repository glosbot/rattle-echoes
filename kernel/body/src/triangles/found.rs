// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the triangles are like in the end: measured on them, not taken from what was wanted.

use super::part::{Part, inside};
use super::wanted::size;
use super::work::pieces;
use geom::{SplineSurface, Surface};
use num::Vec3;

/// So many of the farthest triangles of each piece of work are looked at closely.
const WORST: usize = 48;
/// Triangles that one thread looks at in one go.
const MANY: usize = 50_000;

/// How the triangles came out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// The largest distance of a place on a triangle from the exact surface, and of a place on an exact edge from its
    /// side, in millimetres.
    pub distance: f64,
    /// The largest angle between the normals of the exact surface at two corners of one triangle, in radians.
    pub angle: f64,
    /// The longest side, in millimetres.
    pub longest: f64,
    /// The shortest side, in millimetres.
    pub shortest: f64,
    /// The largest ratio between the longest side of a triangle and its height above it.
    pub ratio: f64,
    /// The smallest and the largest angle in a corner of a triangle or four-sided piece, in radians.
    pub corners: [f64; 2],
}

impl Found {
    pub(super) const NOTHING: Found = Found {
        distance: 0.0,
        angle: 0.0,
        longest: 0.0,
        shortest: f64::INFINITY,
        ratio: 0.0,
        corners: [f64::INFINITY, 0.0],
    };

    pub(super) fn with(self, other: Found) -> Found {
        Found {
            distance: self.distance.max(other.distance),
            angle: self.angle.max(other.angle),
            longest: self.longest.max(other.longest),
            shortest: self.shortest.min(other.shortest),
            ratio: self.ratio.max(other.ratio),
            corners: [self.corners[0].min(other.corners[0]), self.corners[1].max(other.corners[1])],
        }
    }
}

/// Measures the pieces of one face.
pub(super) fn found(surface: &Surface, part: &Part, points: &[Vec3], threads: usize) -> Found {
    let triangles = part.triangles.len();
    let all = triangles + part.quads.len();
    let measured = pieces(all, MANY, threads, |range| {
        let mut result = Found::NOTHING;
        let (mut flat, mut bent) = ([f64::NEG_INFINITY, f64::INFINITY], 0.0f64);
        // The farthest triangles so far, the nearest of them last
        let mut far: Vec<(f64, [u32; 3])> = Vec::new();
        for i in range {
            let mut look = |corners: &[u32]| {
                let own = shape(part, points, corners);
                flat = [flat[0].max(own.corners[0]), flat[1].min(own.corners[1])];
                bent = bent.max(own.angle);
                result = result.with(Found { corners: Found::NOTHING.corners, angle: 0.0, ..own });
            };
            if i < triangles {
                look(&part.triangles[i]);
            } else {
                look(&part.quads[i - triangles]);
            }
            if matches!(surface, Surface::Plane { .. }) {
                continue;
            }
            let halves = if i < triangles {
                [Some(part.triangles[i]), None]
            } else {
                let [a, b, c, d] = part.quads[i - triangles];
                [Some([a, b, c]), Some([a, c, d])]
            };
            for corners in halves.into_iter().flatten() {
                let away = rough(surface, part, points, corners);
                if far.len() < WORST || away > far[far.len() - 1].0 {
                    let at = far.partition_point(|(other, _)| *other >= away);
                    far.insert(at, (away, corners));
                    far.truncate(WORST);
                }
            }
        }
        result.corners = flat.map(|flat| 1f64.atan2(flat));
        result.angle = 2.0 * (bent.sqrt() * 0.5).min(1.0).asin();
        for (away, corners) in far {
            result.distance = result.distance.max(closely(surface, part, points, corners).max(away.min(1e-12)));
        }
        result
    });
    measured.into_iter().fold(Found::NOTHING, Found::with)
}

/// Sides, angles and normals of a triangle or a four-sided piece. The angles are given as the cotangents of the smallest
/// and the largest one, and that between the normals as the square of the way between their ends: a million arcs less.
fn shape(part: &Part, points: &[Vec3], corners: &[u32]) -> Found {
    let mut result = Found::NOTHING;
    let count = corners.len();
    // An angle grows while its cotangent falls, and so does that between two normals with the way between their ends
    let (mut narrow, mut wide, mut bent) = (f64::NEG_INFINITY, f64::INFINITY, 0.0f64);
    let place = |k: usize| part.place(points, corners[k % count]);
    let mut area = 0.0;
    for k in 0..count {
        let (to, from) = (place(k + 1) - place(k), place(k + count - 1) - place(k));
        let long = size(to);
        result.longest = result.longest.max(long);
        result.shortest = result.shortest.min(long);
        let across = size(to.cross(from));
        let flat = to.dot(from) / across.max(f64::MIN_POSITIVE);
        (narrow, wide) = (narrow.max(flat), wide.min(flat));
        area = across;
        for l in k + 1..count {
            let [a, b] = [k, l].map(|k| part.spots[corners[k] as usize].normal);
            bent = bent.max((a - b).dot(a - b));
        }
    }
    result.corners = [narrow, wide];
    result.angle = bent;
    if count == 3 {
        result.ratio = result.longest * result.longest / area.max(f64::MIN_POSITIVE);
    }
    result
}

/// How far the middles of a triangle and of its sides lie from the surface.
fn rough(surface: &Surface, part: &Part, points: &[Vec3], corners: [u32; 3]) -> f64 {
    let places = corners.map(|i| part.place(points, i));
    let at = corners.map(|i| part.spots[i as usize].at);
    let mut far: f64 = 0.0;
    let all = [
        [0.5, 0.5, 0.0],
        [0.0, 0.5, 0.5],
        [0.5, 0.0, 0.5],
        [1.0 / 3.0; 3],
        [0.5, 0.25, 0.25],
        [0.25, 0.5, 0.25],
        [0.25, 0.25, 0.5],
    ];
    // Where a surface bends in one way only, or the same everywhere, the farthest place is one of the first four
    let count = if matches!(surface, Surface::Torus { .. } | Surface::Spline(_)) { 7 } else { 4 };
    for shares in all.into_iter().take(count) {
        far = far.max(off(
            surface,
            mixed(at, shares),
            places[0] * shares[0] + places[1] * shares[1] + places[2] * shares[2],
        ));
    }
    far
}

fn mixed(at: [[f64; 2]; 3], shares: [f64; 3]) -> [f64; 2] {
    [0, 1].map(|axis| (0..3).map(|k| at[k][axis] * shares[k]).sum())
}

/// The distance of a place from the surface, with a longer search where the short one did not find it.
fn near(surface: &Surface, at: [f64; 2], p: Vec3) -> f64 {
    let Surface::Spline(spline) = surface else { return off(surface, at, p) };
    let [u, v] = inside(surface, at);
    match height(spline, [u, v], p, |at| inside(surface, at)) {
        (found, true) => found,
        (least, false) => least.min(spline.nearest_from(p, u, v).distance.abs()),
    }
}

/// The largest distance of any place on a triangle from the surface: on a net of places, and closer around the farthest
/// one three times.
fn closely(surface: &Surface, part: &Part, points: &[Vec3], corners: [u32; 3]) -> f64 {
    const STEPS: i32 = 6;
    let [a, b, c] = corners.map(|i| part.place(points, i));
    let at = corners.map(|i| part.spots[i as usize].at);
    let mut best = (0.0, [1.0 / 3.0, 1.0 / 3.0]);
    let mut width = 1.0;
    for round in 0..4 {
        // First over the whole triangle
        let from = if round == 0 { [0.0; 2] } else { best.1 };
        for i in -STEPS..=STEPS {
            for j in -STEPS..=STEPS {
                let step = width / f64::from(STEPS);
                let (s, t) = (from[0] + f64::from(i) * step, from[1] + f64::from(j) * step);
                if s < 0.0 || t < 0.0 {
                    continue;
                }
                if s + t > 1.0 {
                    continue;
                }
                let r = 1.0 - s - t;
                let away = near(surface, mixed(at, [r, s, t]), a * r + b * s + c * t);
                if away > best.0 {
                    best = (away, [s, t]);
                }
            }
        }
        width /= f64::from(STEPS) * 0.5;
    }
    best.0
}

/// How far a point beside the surface is from it, given about where.
pub(super) fn off(surface: &Surface, at: [f64; 2], p: Vec3) -> f64 {
    match surface {
        Surface::Plane { .. } => 0.0,
        Surface::Spline(spline) => height(spline, inside(surface, at), p, |at| inside(surface, at)).0,
        _ => simple(surface, p).unwrap_or_else(|| surface.nearest(p).distance.abs()),
    }
}

/// The distance of a place from a free surface, sought from these parameters on, and whether it was found: right to the
/// second order. Otherwise it is the distance of the nearest place that was seen, which is no less.
fn height(spline: &SplineSurface, at: [f64; 2], p: Vec3, inside: impl Fn([f64; 2]) -> [f64; 2]) -> (f64, bool) {
    let [mut u, mut v] = at;
    let mut least = f64::INFINITY;
    // Where the place is not above the one with these parameters, Newton's steps lead to the one that it is above
    for _ in 0..6 {
        let (foot, normal) = spline.point_and_normal(u, v);
        let away = p - foot;
        let Some(normal) = normal else { return (size(away).min(least), false) };
        let high = normal.dot(away);
        let beside = away - normal * high;
        if beside.dot(beside) < (1e-4 * high * high).max(1e-10) {
            return (high.abs(), true);
        }
        if size(away) >= least {
            break;
        }
        least = size(away);
        let d = spline.derivatives(u, v);
        let (a, b) = (beside.dot(d.u), beside.dot(d.v));
        let flat = [d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v)];
        let bent = [flat[0] - away.dot(d.uu), flat[1] - away.dot(d.uv), flat[2] - away.dot(d.vv)];
        let area = |[e, f, g]: [f64; 3]| e * g - f * f;
        // With the bend of the surface where that leads downhill
        let [e, f, g] = if bent[0] > 0.0 && area(bent) > 0.01 * area(flat) { bent } else { flat };
        let area = area([e, f, g]);
        if !(area > 1e-12 * e * g) {
            break;
        }
        [u, v] = inside([u + (a * g - b * f) / area, v + (b * e - a * f) / area]);
    }
    // Near the end of an open surface the nearest place is on that end
    (least, false)
}

/// The same for simple surfaces, without the parameters of the place: they need the angles, which take most of the time.
fn simple(surface: &Surface, p: Vec3) -> Option<f64> {
    let length = |x: f64, y: f64| (x * x + y * y).sqrt();
    let distance = match surface {
        Surface::Cylinder { frame, radius } => {
            let local = frame.local(p);
            length(local.x, local.y) - radius
        }
        Surface::Sphere { frame, radius } => size(p - frame.origin) - radius,
        Surface::Cone { frame, radius, half_angle } => {
            let local = frame.local(p);
            let (sin, cos) = half_angle.sin_cos();
            if radius * cos + local.z * sin < 0.0 {
                return None;
            }
            (length(local.x, local.y) - radius) * cos - local.z * sin
        }
        // A tube that crosses the axis has two sides to look at
        Surface::Torus { frame, major, minor } if minor < major => {
            let local = frame.local(p);
            length(length(local.x, local.y) - major, local.z) - minor
        }
        _ => return None,
    };
    Some(distance.abs())
}
