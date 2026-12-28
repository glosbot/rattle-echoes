// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A mould is larger than its part, because the part shrinks while it cools down.

use crate::checks::{finite, missing};
use crate::moved::moved;
use body::exact::{self, Loop, Side};
use body::measure::Patch;
use body::{Body, Shapes, Topology, faces};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// The body as the mould needs it: the part shrinks by these shares of the lengths of the *mould* on the way to what `body`
/// is, along x, y and z of a frame whose origin stays. That is how ISO 294-4 counts, so every length is divided by 1 - share;
/// 0.02 makes 100 mm to 102.04 mm. Below 0 the part grows.
///
/// With three equal shares every surface keeps its kind. Otherwise planes stay planes, and a cylinder or a cone stays one if it
/// runs along an axis of the frame across which the shares are equal. All other surfaces become exact spline surfaces.
pub fn allow_shrinkage(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    frame: &Frame,
    shares: [f64; 3],
) -> Result<Body> {
    if shares.iter().any(|share| !share.is_finite() || *share >= 1.0 || *share <= -1.0) || !finite(frame.origin) {
        return Err(Error::refused("a part shrinks by a share between -1 and 1"));
    }
    let factors = shares.map(|share| 1.0 / (1.0 - share));
    let put = |v: Vec3| {
        frame.x * (v.dot(frame.x) * factors[0])
            + frame.y * (v.dot(frame.y) * factors[1])
            + frame.z * (v.dot(frame.z) * factors[2])
    };
    let (x, y, z) = (put(Vec3::X), put(Vec3::Y), put(Vec3::Z));
    let mut matrix = Matrix { x, y, z, origin: frame.origin - put(frame.origin) };
    if shares[0] == shares[1] && shares[1] == shares[2] {
        // Without the last digits that the frame leaves
        let f = factors[0];
        matrix = Matrix { x: Vec3::X * f, y: Vec3::Y * f, z: Vec3::Z * f, origin: frame.origin * (1.0 - f) };
        return moved(shapes, body, &matrix);
    }
    let mut whole = exact::Body { solid: body.solid, ..exact::Body::default() };
    whole.corners = topology.corners.iter().map(|corner| matrix.point(*corner)).collect();
    for edge in &topology.edges {
        let curve = stretched_curve(&edge.curve, &matrix);
        let [start, end] = edge.corners.unwrap_or_else(|| {
            whole.corners.push(curve.start_point());
            [whole.corners.len() as u32 - 1; 2]
        });
        whole.edges.push(exact::Edge { curve, start, end });
    }
    for (number, face) in topology.faces.iter().enumerate() {
        let patch = Patch::new(shapes, &body.mesh, topology, number)?;
        let side = |&(edge, backwards): &(u32, bool)| Side { edge, forward: !backwards };
        let loops = face.loops.iter().map(|border| Loop::Edges(border.edges.iter().map(side).collect())).collect();
        let surface = stretched(&patch, &matrix)?;
        whole.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: face.reversed, loops });
    }
    faces::body(shapes, &whole)
}

/// Whether two directions still stand across each other and have grown by the same factor, which is given.
fn even(matrix: &Matrix, x: Vec3, y: Vec3) -> Option<f64> {
    let (a, b) = (matrix.vector(x), matrix.vector(y));
    let size = a.length();
    ((b.length() - size).abs() < 1e-12 * size && a.dot(b).abs() < 1e-12 * size * size).then_some(size)
}

fn stretched_curve(edge: &Segment, matrix: &Matrix) -> Segment {
    match &edge.curve {
        Curve::Line { .. } => {
            let (from, to) = (matrix.point(edge.start_point()), matrix.point(edge.end_point()));
            let way = to - from;
            let direction = way.unit().unwrap_or(Vec3::X);
            Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }
        }
        Curve::Circle { frame, radius } if even(matrix, frame.x, frame.y).is_some() => {
            let factor = even(matrix, frame.x, frame.y).unwrap_or(1.0);
            let (x, y) = (matrix.vector(frame.x) / factor, matrix.vector(frame.y) / factor);
            let frame = Frame { origin: matrix.point(frame.origin), x, y, z: x.cross(y) };
            Segment { curve: Curve::Circle { frame, radius: radius * factor }, start: edge.start, end: edge.end }
        }
        _ => {
            let spline = edge.to_spline().moved(matrix);
            let (start, end) = spline.domain();
            Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
        }
    }
}

fn stretched(patch: &Patch, matrix: &Matrix) -> Result<Surface> {
    let surface = patch.surface();
    if let Surface::Plane { frame } = surface {
        let (x, y) = (matrix.vector(frame.x), matrix.vector(frame.y));
        let placed = Frame::new(matrix.point(frame.origin), x.cross(y), x);
        let frame = placed.ok_or_else(|| Error::broken("a plane without a direction"))?;
        return Ok(Surface::Plane { frame });
    }
    if let Surface::Spline(spline) = surface {
        return Ok(Surface::Spline(Arc::new(spline.moved(matrix))));
    }
    if let Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } = surface
        && let Some(factor) = even(matrix, frame.x, frame.y)
        && matrix.vector(frame.z).cross(frame.z).length() < 1e-12 * matrix.vector(frame.z).length()
    {
        let along = matrix.vector(frame.z).length();
        let placed = Frame { origin: matrix.point(frame.origin), ..*frame };
        return Ok(match surface {
            Surface::Cone { radius, half_angle, .. } => Surface::Cone {
                frame: placed,
                radius: radius * factor,
                half_angle: (half_angle.tan() * factor / along).atan(),
            },
            Surface::Cylinder { radius, .. } => Surface::Cylinder { frame: placed, radius: radius * factor },
            _ => return Err(Error::broken("a round wall that is none")),
        });
    }
    let [(from, to), (low, high)] = patch.range()?;
    let to = to.min(from + TAU);
    // The curve that is turned: along v at the first u
    let (frame, curve) = match surface {
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => {
            let (a, b) = (surface.point(from, low), surface.point(from, high));
            let direction = (b - a).unit().ok_or_else(|| Error::broken("a round wall without a height"))?;
            (frame, Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
        }
        Surface::Sphere { frame, radius } | Surface::Torus { frame, minor: radius, .. } => {
            let out = frame.x * from.cos() + frame.y * from.sin();
            let middle = if let Surface::Torus { major, .. } = surface { out * *major } else { Vec3::ZERO };
            let across = Frame { origin: frame.origin + middle, x: out, y: frame.z, z: out.cross(frame.z) };
            let curve = Curve::Circle { frame: across, radius: *radius };
            (frame, Segment { curve, start: low, end: high.min(low + TAU) })
        }
        _ => return Err(missing("shrinkage that is not even, for this surface")),
    };
    let turned = SplineSurface::revolved(&curve.to_spline(), frame, 0.0, to - from);
    Ok(Surface::Spline(Arc::new(turned.moved(matrix))))
}
