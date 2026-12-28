// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The exact curves in which a surface meets a level plane.

use super::Run;
use super::follow::{Rule, Track};
use crate::measure::Ground;
use geom::crossing::{Area, surfaces};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Matrix, Vec3};
use std::sync::Arc;

/// Below this sine a direction lies in a plane: 1e-7 mm on 100 mm.
const PARALLEL: f64 = 1e-9;
/// A plane this close to a centre goes through it, in millimetres.
const THROUGH: f64 = 1e-7;
/// `crossing` wants a tolerance for curves that it has to trace. None of these here are.
const TRACED: f64 = 1e-6;
/// Two surfaces whose cuts meet at a smaller sine do not settle a point.
const STEEP: f64 = 1e-3;

/// All curves of a surface in the plane z = `height`, moved down to z = 0: none where the plane misses the surface or only
/// touches it. `None` where the surface has curves without a name.
pub fn curves(surface: &Surface, height: f64) -> Option<Vec<Curve>> {
    if let Surface::Torus { frame, major, minor } = surface {
        let highest = major * frame.z.cross(Vec3::Z).length() + minor;
        if (height - frame.origin.z).abs() >= highest - TRACED {
            return Some(Vec::new());
        }
    }
    // Of a torus only two cuts are circles. The others would be traced, which takes a thousand times as long.
    let is_known = match surface {
        Surface::Torus { frame, .. } => {
            let lean = frame.z.z.abs();
            frame.z.cross(Vec3::Z).length() <= PARALLEL
                || lean <= PARALLEL && (frame.origin.z - height).abs() <= THROUGH
        }
        Surface::Spline(_) => false,
        _ => true,
    };
    if !is_known {
        return None;
    }
    let plane = Surface::Plane { frame: Frame { origin: Vec3::Z * height, ..Frame::WORLD } };
    // An error says that the crossing has no name: a parabola or a hyperbola.
    let found = surfaces(&Area::whole(surface.clone()), &Area::whole(plane), TRACED).ok()?;
    let down = Matrix { origin: Vec3::Z * -height, ..Matrix::IDENTITY };
    if !found.unclear.is_empty() || found.lines.iter().any(|line| !line.exact) {
        return None;
    }
    found.lines.iter().map(|line| line.segment.curve.moved(&down)).collect()
}

/// Whether the plane z = `height` touches the inner side of a torus, up to `near` millimetres. The curve crosses itself
/// there, so that nothing can be followed through that place.
pub fn is_saddle(surface: &Surface, height: f64, near: f64) -> bool {
    let Surface::Torus { frame, major, minor } = surface else { return false };
    let highest = major * frame.z.cross(Vec3::Z).length();
    ((height - frame.origin.z).abs() - (highest - minor).abs()).abs() <= near
}

/// The way of a run along a surface that has no curve with a name there: a parabola or a hyperbola as an exact spline, any
/// other curve as a spline of degree 3 at most 1e-6 mm beside the true one. `None` where it cannot be followed.
pub fn followed(ground: &Ground, height: f64, run: &Run, ends: [Vec3; 2]) -> Option<Vec<Segment>> {
    let track = Track { ground, rule: Rule::Plane { normal: Vec3::Z, height } };
    let up = Vec3::Z * height;
    let lifted: Vec<Vec3> = run.points.iter().map(|&p| p + up).collect();
    let is_ring = (ends[0] - ends[1]).length() <= super::SAME;
    let ends = ends.map(|end| end + up);
    let found = match ground.surface {
        Surface::Cone { .. } if !is_ring => conic(&track, ends).map(|segment| vec![segment]),
        _ => None,
    };
    let found = found.or_else(|| track.curve(&lifted, (!is_ring).then_some(ends)))?;
    let down = Matrix { origin: -up, ..Matrix::IDENTITY };
    found.iter().map(|segment| segment.moved(&down)).collect()
}

/// The piece of a parabola or a hyperbola between two places of a cone. Its two tangents and one more place settle it.
fn conic(track: &Track, [start, end]: [Vec3; 2]) -> Option<Segment> {
    let Surface::Cone { frame, radius, half_angle } = track.ground.surface else { return None };
    let across = (end - start).unit()?;
    let [a, b] = [start, end].map(|end| track.place(end, across));
    let (a, b) = (a?, b?);
    let chord = end - start;
    // Where the tangents meet
    let det = a.way.cross(b.way).z;
    let share = chord.cross(b.way).z / det;
    let top = start + a.way * share;
    if !(share.is_finite() && (top - start).dot(chord) > 0.0 && (end - top).dot(chord) > 0.0) {
        return None;
    }
    let middle = (start + end) / 2.0;
    let from = frame.local(middle);
    let way = frame.local(top) - from;
    let slope = half_angle.tan();
    // How far the cone reaches out at the height of a place, as a function of the way to the top
    let (out, more) = (radius + from.z * slope, way.z * slope);
    let square = way.x * way.x + way.y * way.y - more * more;
    let half = from.x * way.x + from.y * way.y - out * more;
    let rest = from.x * from.x + from.y * from.y - out * out;
    let root = (half * half - square * rest).sqrt();
    let candidates = [(-half + root) / square, (-half - root) / square, -rest / (2.0 * half)];
    let spline = |s: f64| Spline {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: vec![start, top, end],
        weights: vec![1.0, s / (1.0 - s), 1.0],
    };
    let is_on = |spline: &Spline| {
        [0.1, 0.25, 0.5, 0.75, 0.9]
            .iter()
            .all(|&t| track.ground.surface.nearest(spline.point(t)).distance.abs() <= 1e-8)
    };
    let fits = candidates.into_iter().filter(|s| *s > 0.0 && *s < 1.0).map(spline).find(is_on)?;
    Some(Segment { curve: Curve::Spline(Arc::new(fits)), start: 0.0, end: 1.0 })
}

/// The point near another one in which two surfaces and the plane z = `height` meet, moved down to z = 0.
pub fn shared(grounds: [&Ground; 2], height: f64, near: Vec3) -> Option<Vec3> {
    let track = Track { ground: grounds[0], rule: Rule::Plane { normal: Vec3::Z, height } };
    let mut p = near + Vec3::Z * height;
    // Along the curve on the first surface towards the second one
    for _ in 0..40 {
        let foot = grounds[1].nearest(p);
        let normal = grounds[1].normal(&foot)?;
        let here = track.place(p, track.place(p, Vec3::X).or_else(|| track.place(p, Vec3::Y))?.way)?;
        let slope = normal.dot(here.way);
        if slope.abs() < STEEP {
            return None;
        }
        let next = here.point - here.way * ((foot.distance + (here.point - p).dot(normal)) / slope);
        let step = (next - p).length();
        p = next;
        if step <= 1e-10 {
            return Some(p - Vec3::Z * height);
        }
    }
    None
}

/// Where a cone has its tip.
pub fn tip(surface: &Surface) -> Option<Vec3> {
    match surface {
        Surface::Cone { frame, radius, half_angle } => Some(frame.origin - frame.z * (radius / half_angle.tan())),
        _ => None,
    }
}

/// The curve along which a run through the mesh goes: of those with the outside of the body on its right, the nearest.
pub fn fitting(curves: &[Curve], surface: &Surface, height: f64, run: &Run) -> Option<Curve> {
    if curves.len() < 2 {
        return curves.first().cloned();
    }
    // The direction is surest on the longest stretch
    let length = |i: &usize| (run.points[i + 1] - run.points[*i]).length();
    let longest = (0..run.outside.len()).max_by(|a, b| length(a).total_cmp(&length(b)))?;
    let (from, to) = (run.points[longest], run.points[longest + 1]);
    let (middle, right) = ((from + to) / 2.0, (to - from).cross(Vec3::Z));
    let normal = |p: Vec3| {
        let foot = surface.nearest(Vec3::new(p.x, p.y, height));
        surface.normal(foot.u, foot.v).unwrap_or(Vec3::ZERO)
    };
    let side = normal(middle).dot(run.outside[longest]);
    let foot = |curve: &Curve| curve.point(curve.nearest(middle));
    let away = |curve: &Curve| (foot(curve) - middle).length();
    let fits = curves.iter().filter(|curve| normal(foot(curve)).dot(right) * side > 0.0);
    fits.min_by(|a, b| away(a).total_cmp(&away(b))).cloned()
}
