// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines of equal u and v on round and free faces: they show how a face bends, where no edge does.

use body::{Body, Shapes, Topology, Trimmed, by_parameter};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// How the lines of a face lie: from the lowest to the highest value of u and of v, and whether they close.
struct Room {
    u: [f64; 2],
    v: [f64; 2],
    round: [bool; 2],
}

/// The part of the parameters that a face uses. Around an axis it is always the whole turn: the borders cut it.
fn room(surface: &Surface, points: &[Vec3]) -> Option<Room> {
    let along = |axis: &Frame| {
        let heights = points.iter().map(|&p| axis.local(p).z);
        heights.fold([f64::MAX, f64::MIN], |[low, high], z| [low.min(z), high.max(z)])
    };
    let turn = [0.0, TAU];
    Some(match surface {
        Surface::Plane { .. } => return None,
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => {
            Room { u: turn, v: along(frame), round: [true, false] }
        }
        Surface::Sphere { .. } => Room { u: turn, v: [-FRAC_PI_2, FRAC_PI_2], round: [true, false] },
        Surface::Torus { .. } => Room { u: turn, v: turn, round: [true, true] },
        Surface::Spline(spline) => {
            let [u, v] = [spline.domain_u(), spline.domain_v()].map(|(first, last)| [first, last]);
            Room { u, v, round: [false, false] }
        }
    })
}

/// The values in the range that divide it in `count + 1` even parts, or in `count` parts where it closes.
fn values([low, high]: [f64; 2], round: bool, count: u32) -> impl Iterator<Item = f64> {
    let parts = f64::from(if round { count } else { count + 1 });
    let first = u32::from(!round);
    (0..count).map(move |i| low + (high - low) * f64::from(i + first) / parts)
}

/// The curve on a surface along which v changes and u stays, or the other way round when `is_v`.
fn line(surface: &Surface, value: f64, [low, high]: [f64; 2], is_v: bool) -> Option<Segment> {
    let at = |t: f64| if is_v { surface.point(t, value) } else { surface.point(value, t) };
    let circle = |origin: Vec3, x: Vec3, towards: Vec3| {
        let z = x.cross(towards).unit()?;
        let radius = (at(0.0) - origin).length();
        let frame = Frame { origin, x, y: z.cross(x), z };
        (radius > 1e-6).then_some(Segment { curve: Curve::Circle { frame, radius }, start: low, end: high })
    };
    match surface {
        Surface::Plane { .. } => None,
        // Whole circles around the axis
        Surface::Cylinder { frame, .. }
        | Surface::Cone { frame, .. }
        | Surface::Sphere { frame, .. }
        | Surface::Torus { frame, .. }
            if is_v =>
        {
            let origin = (at(0.0) + at(std::f64::consts::PI)) / 2.0;
            circle(origin, (at(0.0) - origin).unit()?, frame.y * (at(0.0) - origin).dot(frame.x).signum())
        }
        Surface::Cylinder { .. } | Surface::Cone { .. } => {
            let (origin, end) = (at(low), at(high));
            let direction = (end - origin).unit()?;
            Some(Segment { curve: Curve::Line { origin, direction }, start: 0.0, end: (end - origin).length() })
        }
        Surface::Sphere { frame, .. } => circle(frame.origin, (at(0.0) - frame.origin).unit()?, frame.z),
        Surface::Torus { frame, major, .. } => {
            let out = frame.x * value.cos() + frame.y * value.sin();
            circle(frame.origin + out * *major, out, frame.z)
        }
        Surface::Spline(_) => by_parameter(&|t| Some(at(t)), low, high),
    }
}

/// `count[0]` lines of equal u and `count[1]` of equal v on each face that is not flat, cut at its borders, each with the
/// number of its face. Around a whole turn they stand evenly; elsewhere they divide the face, or the whole surface under
/// it when that is a spline, in even parts.
pub(super) fn grid(shapes: &Shapes, body: &Body, topology: &Topology, count: [u32; 2]) -> Result<Vec<(Segment, u32)>> {
    let mut found = Vec::new();
    if count == [0, 0] {
        return Ok(found);
    }
    let trimmed = Trimmed::new(shapes, body, topology, None)?;
    for (number, face) in (0..).zip(&topology.faces) {
        let surface = trimmed.surface(number);
        let corners = face.triangles.iter().flat_map(|&t| body.mesh.triangles[t as usize]);
        let points: Vec<Vec3> = corners.map(|i| body.mesh.points[i as usize]).collect();
        let Some(room) = room(surface, &points) else { continue };
        for (is_v, own, other) in [(false, room.u, room.v), (true, room.v, room.u)] {
            let k = usize::from(is_v);
            for value in values(own, room.round[k], count[k]) {
                let missing = || Error::limit("a line of equal u or v that cannot be followed on its face");
                let curve = match line(surface, value, other, is_v) {
                    Some(curve) => curve,
                    // At the tip of a cone or the pole of a ball the line is a point
                    None if !matches!(surface, Surface::Spline(_)) => continue,
                    None => return Err(missing()),
                };
                found.extend(trimmed.on_face(number, &curve)?.into_iter().map(|piece| (piece, number)));
            }
        }
    }
    Ok(found)
}
