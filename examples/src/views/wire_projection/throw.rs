// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the designs of this operation need again and again: the throw itself, and pieces of curves to look at.

use echoes_kernel::{
    Body, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    topology,
    view::{Throw, project_on},
};

/// A rule for faces: the face and the direction in which it looks.
type Fits<'a> = &'a dyn Fn(&echoes_kernel::Face, Vec3) -> bool;

/// The pieces of the curves that a throw leaves on a body, onto the faces that fit, or onto all.
pub(super) fn thrown(
    shapes: &Shapes,
    body: &Body,
    faces: Option<Fits>,
    curves: &[Segment],
    how: Throw,
) -> Result<Vec<Segment>> {
    let own = topology(shapes, body)?;
    let wanted: Option<Vec<u32>> = faces.map(|fits| {
        let out = |face: &echoes_kernel::Face| {
            let surface = &shapes.surfaces[face.surface as usize];
            let foot = surface.nearest(face.centre);
            let normal = surface.normal(foot.u, foot.v).unwrap_or(Vec3::ZERO);
            if face.reversed { -normal } else { normal }
        };
        (0..).zip(&own.faces).filter(|(_, face)| fits(face, out(face))).map(|(number, _)| number).collect()
    });
    let found = project_on(shapes, (body, &own), wanted.as_deref(), curves, how)?;
    Ok(found.wires.into_iter().flat_map(|wire| wire.pieces).map(|piece| piece.curve).collect())
}

pub(super) fn line(from: Vec3, to: Vec3) -> Result<Segment> {
    crate::draw::line(from, to)
}

/// The sides of a closed chain of corners.
pub(super) fn closed(corners: &[Vec3]) -> Result<Vec<Segment>> {
    corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| line(*a, *b)).collect()
}

/// How far a point is from the nearest of some curves.
pub(super) fn off(curves: &[Segment], point: Vec3) -> f64 {
    let far = |curve: &Segment| {
        let p = match curve.curve {
            Curve::Line { .. } => {
                // The nearest place of a straight piece, not of the whole line.
                let (from, way) = (curve.start_point(), curve.end_point() - curve.start_point());
                from + way * ((point - from).dot(way) / way.dot(way)).clamp(0.0, 1.0)
            }
            _ => curve.curve.point(curve.nearest(point)),
        };
        (p - point).length()
    };
    curves.iter().map(far).fold(f64::INFINITY, f64::min)
}

/// Some places along each curve, ends included.
pub(super) fn places(curves: &[Segment]) -> impl Iterator<Item = Vec3> {
    curves.iter().flat_map(|c| (0..=16).map(|i| c.curve.point(c.start + (c.end - c.start) * f64::from(i) / 16.0)))
}
