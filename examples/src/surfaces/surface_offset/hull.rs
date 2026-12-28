// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The hull of the rowing boat: its cross sections, and the lines and parts of its curved surface.

use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    file::faces::Piece,
    surface::{SplineSurface, Surface, stitch_pieces},
};
use std::sync::Arc;

/// Length of the boat and height of its sides.
pub(super) const LONG: f64 = 170.0;
pub(super) const HIGH: f64 = 30.0;

/// The hull's cross section at a share `s` of the length: from the right edge down to the keel and up to the left.
pub(super) fn section(beam: f64, s: f64) -> Result<Segment> {
    // Widest a little behind the middle, narrow at the bow
    let half = beam / 2.0 * [0.76, 1.0, 0.9, 0.6][(s * 3.0).round() as usize];
    let points = [(half, HIGH), (0.78 * half, 0.32 * HIGH), (0.0, 0.0), (-0.78 * half, 0.32 * HIGH), (-half, HIGH)];
    let points = points.map(|(x, y)| Vec3::new(x, y, 0.0));
    let curve = Spline::through(&points, None, None).map_err(Error::refused)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}

/// An upright plane across the boat, with x to the side and y up.
pub(super) fn across(x: f64) -> Frame {
    Frame { origin: Vec3::new(x, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X }
}

pub(super) fn surface_of(shapes: &Shapes, body: &Body) -> Result<Arc<SplineSurface>> {
    match body.mesh.surfaces.first().map(|number| &shapes.surfaces[*number as usize]) {
        Some(Surface::Spline(surface)) => Ok(surface.clone()),
        _ => Err(Error::broken("the hull is one curved surface")),
    }
}

/// Where along the surface the plane across the boat at `x` lies: whether its first direction runs along the
/// boat, and the value of that direction there.
fn place_of(surface: &SplineSurface, x: f64) -> (bool, f64) {
    let (u, v) = (surface.domain_u(), surface.domain_v());
    let x_at = |a: f64, b: f64| surface.line_at_u(a).point(b).x;
    let along_u = (x_at(u.1, v.0) - x_at(u.0, v.0)).abs() > LONG / 2.0;
    let (from, to) = if along_u { u } else { v };
    let here = |t: f64| if along_u { x_at(t, v.0) } else { x_at(u.0, t) };
    let rises = here(to) > here(from);
    let (mut low, mut high) = (from, to);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if (here(middle) < x) == rises {
            low = middle;
        } else {
            high = middle;
        }
    }
    (along_u, low)
}

/// The curve of the hull across the boat at `x`, drawn in the plane there, from the left edge to the right one.
pub(super) fn cross_section(shapes: &Shapes, hull: &Body, x: f64) -> Result<Segment> {
    let surface = surface_of(shapes, hull)?;
    let (along_u, at) = place_of(&surface, x);
    let mut curve = if along_u { surface.line_at_u(at) } else { surface.line_at_v(at) };
    curve.points = curve.points.iter().map(|p| Vec3::new(p.y, p.z, 0.0)).collect();
    let (start, end) = curve.domain();
    let segment = Segment { curve: Curve::Spline(Arc::new(curve)), start, end };
    Ok(if segment.start_point().x < 0.0 { segment } else { Segment { start: end, end: start, ..segment } })
}

/// The hull from the stern up to `x`: the same surface, cut off along one of its own lines.
pub(super) fn back_part(shapes: &mut Shapes, hull: &Body, x: f64) -> Result<Body> {
    let surface = surface_of(shapes, hull)?;
    let (along_u, at) = place_of(&surface, x);
    let (u, v) = (surface.domain_u(), surface.domain_v());
    let part = if along_u { surface.piece((u.0, at), v) } else { surface.piece(u, (v.0, at)) };
    let (u, v) = (part.domain_u(), part.domain_v());
    let edge =
        |curve: Spline, from: f64, to: f64| Segment { curve: Curve::Spline(Arc::new(curve)), start: from, end: to };
    // Around the part with the two directions of the surface: forwards, forwards, backwards, backwards
    let border = vec![
        edge(part.line_at_v(v.0), u.0, u.1),
        edge(part.line_at_u(u.1), v.0, v.1),
        edge(part.line_at_v(v.1), u.1, u.0),
        edge(part.line_at_u(u.0), v.1, v.0),
    ];
    let piece = Piece { surface: Surface::Spline(Arc::new(part)), borders: vec![border] };
    let mut sewn = stitch_pieces(shapes, &[piece], 1e-5, false)?;
    sewn.bodies.pop().ok_or_else(|| Error::broken("a part of the hull without a body"))
}
