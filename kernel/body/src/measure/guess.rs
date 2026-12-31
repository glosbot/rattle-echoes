// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The lines, circles and ellipses that an edge could be: from the surfaces on its sides, or from its points alone.

use super::SAME;
use super::ground::Ground;
use geom::{Curve, Frame, Surface};
use num::Vec3;
use std::sync::Arc;

/// Places on a surface whose u or v differ by less than this lie on one of its lines, in mm along it. The curve itself is
/// then compared with every sample.
const NEAR: f64 = 1e-5;

/// Up to this difference in millimetres two radii are equal, and two axes meet.
const EQUAL: f64 = 1e-9;

/// The circles that surfaces have by themselves: around an axis and around the tube of a torus.
pub(super) fn circles(surfaces: &[&Ground], samples: &[Vec3]) -> Vec<Curve> {
    let mut circles: Vec<Curve> = touching(surfaces).into_iter().collect();
    let mut around = |centre: Vec3, axis: Vec3, radius: Option<f64>| {
        let Some(axis) = axis.unit() else { return };
        let (mut height, mut out) = (0.0, 0.0);
        for &p in samples {
            let up = (p - centre).dot(axis);
            height += up;
            out += (p - centre - axis * up).length();
        }
        let count = samples.len() as f64;
        let radius = radius.unwrap_or(out / count);
        if let Some(frame) = Frame::around(centre + axis * (height / count), axis).filter(|_| radius > SAME) {
            circles.push(Curve::Circle { frame, radius });
        }
    };
    for ground in surfaces {
        match ground.surface {
            Surface::Plane { .. } | Surface::Sphere { .. } | Surface::Spline(_) => {}
            Surface::Cylinder { frame, radius } => around(frame.origin, frame.z, Some(*radius)),
            Surface::Cone { frame, .. } => around(frame.origin, frame.z, None),
            Surface::Torus { frame, major, minor } => {
                around(frame.origin, frame.z, None);
                let (sin, cos) = ground.nearest(samples[samples.len() / 2]).u.sin_cos();
                let out = frame.x * cos + frame.y * sin;
                around(frame.origin + out * *major, out.cross(frame.z), Some(*minor));
            }
        }
    }
    circles
}

/// The lines of the spline surfaces, with a fixed u or a fixed v, on which all of the samples seem to lie: the rim of an
/// extruded spline is the spline itself, moved.
pub(super) fn own_lines(surfaces: &[&Ground], samples: &[Vec3]) -> Vec<Curve> {
    let mut lines = Vec::new();
    let last = samples.len() - 1;
    for ground in surfaces {
        let Surface::Spline(spline) = ground.surface else { continue };
        let feet = [1, 3, 4, 5, 7].map(|part| ground.nearest(samples[last * part / 8]));
        let on = spline.derivatives(feet[2].u, feet[2].v);
        for (is_u, at, (first, end), speed) in [
            (true, feet.map(|foot| foot.u), spline.domain_u(), on.u.length()),
            (false, feet.map(|foot| foot.v), spline.domain_v(), on.v.length()),
        ] {
            // Rims lie exactly at an end of the surface, and a seam at both of them
            let same = |a: f64, b: f64| (a - b).abs() * speed <= NEAR;
            let middle = [first, end].into_iter().find(|&rim| same(rim, at[2])).unwrap_or(at[2]);
            let is_end = middle == first || middle == end;
            if at.iter().all(|&at| same(at, middle) || is_end && (same(at, first) || same(at, end))) {
                let line = if is_u { spline.line_at_u(middle) } else { spline.line_at_v(middle) };
                lines.push(Curve::Spline(Arc::new(line)));
            }
        }
    }
    lines
}

/// The circle on which two surfaces touch each other and have no other place in common: a ball in a cone, or a tube that
/// lies on a plane, as the rounded foot of a round post does.
pub(super) fn touching(surfaces: &[&Ground]) -> Option<Curve> {
    ball_in_cone(surfaces).or_else(|| tube_on_plane(surfaces))
}

/// The circle on which a torus lies on a plane.
fn tube_on_plane(surfaces: &[&Ground]) -> Option<Curve> {
    let [a, b] = surfaces else { return None };
    let ((Surface::Torus { frame, major, minor }, Surface::Plane { frame: plane })
    | (Surface::Plane { frame: plane }, Surface::Torus { frame, major, minor })) = (a.surface, b.surface)
    else {
        return None;
    };
    let height = (plane.origin - frame.origin).dot(plane.z);
    // Over the whole circle the plane leaves the tube by less than what counts as none
    let tilt = frame.z.cross(plane.z).length() * (major + minor);
    if tilt > SAME || (height.abs() - minor).abs() > SAME || *major <= SAME {
        return None;
    }
    let frame = Frame::around(frame.origin + plane.z * height, frame.z)?;
    Some(Curve::Circle { frame, radius: *major })
}

/// The circle on which a ball touches a cone from inside. Points beside it tell neither its height nor its radius well.
fn ball_in_cone(surfaces: &[&Ground]) -> Option<Curve> {
    let [a, b] = surfaces else { return None };
    let ((Surface::Cone { frame, radius, half_angle }, Surface::Sphere { frame: ball, radius: size })
    | (Surface::Sphere { frame: ball, radius: size }, Surface::Cone { frame, radius, half_angle })) =
        (a.surface, b.surface)
    else {
        return None;
    };
    let height = (ball.origin - frame.origin).dot(frame.z);
    let away = (ball.origin - frame.origin - frame.z * height).length();
    let (sin, cos) = half_angle.sin_cos();
    // From a point of the axis to the cone
    let far = (radius + height * sin / cos) * cos;
    if away > SAME || (far - size).abs() > SAME {
        return None;
    }
    let frame = Frame::around(frame.origin + frame.z * (height - far * sin), frame.z)?;
    Some(Curve::Circle { frame, radius: far * cos })
}

/// The planes in which two cylinders of equal radius cross whose axes meet: the two that halve the angles between them.
/// Near the place where the four parts of the crossing come together the surfaces touch, and points tell little there.
fn halving(surfaces: &[&Ground]) -> Option<[(Vec3, Vec3); 2]> {
    let [a, b] = surfaces else { return None };
    let (Surface::Cylinder { frame: one, radius }, Surface::Cylinder { frame: two, radius: other }) =
        (a.surface, b.surface)
    else {
        return None;
    };
    let (across, away) = (one.z.cross(two.z), two.origin - one.origin);
    let square = across.dot(across);
    if square < 1e-6 || (radius - other).abs() > EQUAL || away.dot(across).abs() > EQUAL * square.sqrt() {
        return None;
    }
    let middle = one.origin + one.z * (away.cross(two.z).dot(across) / square);
    Some([(middle, (one.z + two.z).unit()?), (middle, (one.z - two.z).unit()?)])
}

/// The ellipses in which the plane of the samples cuts the cylinders and cones.
pub(super) fn ellipses(surfaces: &[&Ground], samples: &[Vec3]) -> Vec<Curve> {
    if let Some(planes) = halving(surfaces) {
        return planes.into_iter().filter_map(|plane| sections(&surfaces[..1], plane).pop()).collect();
    }
    let plane = surfaces.iter().find_map(|ground| match ground.surface {
        Surface::Plane { frame } => Some((frame.origin, frame.z)),
        _ => None,
    });
    plane.or_else(|| flat(samples)).map_or_else(Vec::new, |plane| sections(surfaces, plane))
}

/// The ellipses in which a plane cuts the cylinders and cones.
fn sections(surfaces: &[&Ground], (through, normal): (Vec3, Vec3)) -> Vec<Curve> {
    let section = |ground: &&Ground| {
        let (frame, radius, slope) = match ground.surface {
            Surface::Cylinder { frame, radius } => (frame, *radius, 0.0),
            Surface::Cone { frame, radius, half_angle } => (frame, *radius, half_angle.tan()),
            _ => return None,
        };
        // Seen across the axis and the direction in which the plane falls, it is a line that meets both outlines.
        let up = normal.dot(frame.z);
        let out = (normal - frame.z * up).unit()?;
        let (side, offset) = (normal.dot(out), normal.dot(through - frame.origin));
        let (right, left) = (up + side * slope, up - side * slope);
        if right * left < 1e-6 {
            return None;
        }
        let heights = [(offset - side * radius) / right, (offset + side * radius) / left];
        let [a, b] = [1.0, -1.0].map(|way| {
            let height = heights[if way > 0.0 { 0 } else { 1 }];
            (way * (radius + slope * height), height)
        });
        let (beside, height) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let major = (a.0 - b.0).hypot(a.1 - b.1) / 2.0;
        let minor = ((radius + slope * height).powi(2) - beside * beside).sqrt();
        let long = out * (a.0 - b.0) + frame.z * (a.1 - b.1);
        oval(Frame::new(frame.origin + out * beside + frame.z * height, normal, long)?, major, minor)
    };
    surfaces.iter().filter_map(section).collect()
}

/// An ellipse, or the circle that it hardly differs from. `None` when it is nearly a line.
fn oval(frame: Frame, major: f64, minor: f64) -> Option<Curve> {
    if major - minor <= SAME {
        return (minor > SAME).then_some(Curve::Circle { frame, radius: major });
    }
    (minor > SAME).then_some(Curve::Ellipse { frame, major, minor })
}

/// The plane through points along a curve. `None` when they are nearly on a line.
fn flat(points: &[Vec3]) -> Option<(Vec3, Vec3)> {
    let base = points[0];
    let across = points.windows(2).fold(Vec3::ZERO, |sum, p| sum + (p[0] - base).cross(p[1] - base));
    let far = points.iter().map(|p| (*p - base).length()).fold(0.0, f64::max);
    (across.length() > 1e-6 * far * far).then(|| (base, across.unit().unwrap_or(Vec3::Z)))
}

pub(super) fn line(samples: &[Vec3]) -> Option<Curve> {
    let (origin, end) = (samples[0], samples[samples.len() - 1]);
    Some(Curve::Line { origin, direction: (end - origin).unit()? })
}

/// The circle through three of the points, far from each other.
pub(super) fn circle(samples: &[Vec3], ring: bool) -> Option<Curve> {
    let last = samples.len() - 1;
    let [i, j] = if ring { [last / 3, 2 * last / 3] } else { [last / 2, last] };
    if i == 0 || i == j {
        return None;
    }
    let (a, b) = (samples[i] - samples[0], samples[j] - samples[0]);
    let normal = a.cross(b);
    let square = normal.dot(normal);
    if square <= 1e-18 * a.dot(a) * b.dot(b) {
        return None;
    }
    let middle = (b.cross(normal) * a.dot(a) - a.cross(normal) * b.dot(b)) / (2.0 * square);
    let frame = Frame::around(samples[0] + middle, normal)?;
    Some(Curve::Circle { frame, radius: middle.length() })
}

/// The ellipse through five points of a ring.
pub(super) fn ellipse(samples: &[Vec3]) -> Option<Curve> {
    let (base, normal) = flat(samples)?;
    let plane = Frame::around(base, normal)?;
    let last = samples.len() - 1;
    let p = [0, 1, 2, 3, 4].map(|i| plane.local(samples[i * last / 5]));
    // Two lines that hold four of the points are a curve of the second degree, and so are two others. The right sum of
    // both holds the fifth point, too.
    let line = |a: Vec3, b: Vec3| [a.y - b.y, b.x - a.x, a.x * b.y - b.x * a.y];
    let pair = |l: [f64; 3], m: [f64; 3]| {
        let at = |l: [f64; 3]| l[0] * p[4].x + l[1] * p[4].y + l[2];
        let mixed = |i: usize, j: usize| l[i] * m[j] + l[j] * m[i];
        ([l[0] * m[0], mixed(0, 1), l[1] * m[1], mixed(0, 2), mixed(1, 2), l[2] * m[2]], at(l) * at(m))
    };
    let (one, two) = (pair(line(p[0], p[1]), line(p[2], p[3])), pair(line(p[1], p[2]), line(p[3], p[0])));
    // a x² + b x y + c y² + d x + e y + f = 0
    let [mut a, mut b, mut c, mut d, mut e, mut f] = [0, 1, 2, 3, 4, 5].map(|i| one.0[i] * two.1 - two.0[i] * one.1);
    if a + c < 0.0 {
        [a, b, c, d, e, f] = [-a, -b, -c, -d, -e, -f];
    }
    let bent = 4.0 * a * c - b * b;
    let (x, y) = ((b * e - 2.0 * c * d) / bent, (b * d - 2.0 * a * e) / bent);
    let level = -f - (d * x + e * y) / 2.0;
    let (middle, half) = ((a + c) / 2.0, (a - c).hypot(b) / 2.0);
    if !(bent > 0.0 && level > 0.0 && middle > half) {
        return None;
    }
    // It bends most along the major axis, so that is where the sum of the squares grows least.
    let (sin, cos) = (b.atan2(a - c) / 2.0).sin_cos();
    let frame = Frame::new(plane.point(Vec3::new(x, y, 0.0)), plane.z, plane.vector(Vec3::new(-sin, cos, 0.0)))?;
    oval(frame, (level / (middle - half)).sqrt(), (level / (middle + half)).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tube_on_a_plane() {
        let tube = Surface::Torus { frame: Frame::around(Vec3::Z * 3.0, Vec3::Z).unwrap(), major: 5.0, minor: 1.0 };
        let level = |z: f64| Surface::Plane { frame: Frame::around(Vec3::new(9.0, 2.0, z), Vec3::Z).unwrap() };
        let found = |z: f64| {
            let plane = level(z);
            touching(&[&Ground::new(&plane), &Ground::new(&tube)])
        };
        for z in [2.0, 4.0] {
            let Some(Curve::Circle { frame, radius }) = found(z) else { panic!("no circle at {z}") };
            assert!((frame.origin - Vec3::Z * z).length() < 1e-12 && radius == 5.0);
        }
        // A plane that cuts the tube, and one beside it
        assert!(found(2.001).is_none() && found(1.999).is_none());
    }
}
