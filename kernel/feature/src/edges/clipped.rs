// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bevels that end at a round wall.
//!
//! The tool goes on into the wall, and a cylinder or a cone with the facets of the wall takes the rest of it off again.

use super::cut::Cut;
use super::path::Path;
use super::tool::closed;
use super::{MARGIN, missing};
use body::{Body, Mesh, Shapes, Topology};
use geom::{DISTANCE, Frame, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

fn along() -> Error {
    missing("a bevel that ends almost along a round wall")
}

/// The parameter at which the whole cross-section is behind a wall, once the edge has ended there.
pub(super) fn behind(shapes: &Shapes, topology: &Topology, cut: &Cut, end: usize, face: u32) -> Result<f64> {
    /// So many steps are tried, each an eighth of the size of the bevel.
    const STEPS: u32 = 48;
    let site = &cut.site;
    let surface = &shapes.surfaces[topology.faces[face as usize].surface as usize];
    let section = cut.section(2.0 * MARGIN)?;
    let own = side(surface, inner(cut, end));
    let wide = if matches!(site.path, Path::Circle(_)) { site.at.x } else { 1.0 };
    let step = (cut.reach[0] + cut.reach[1]) / 16.0 / wide * if end == 0 { -1.0 } else { 1.0 };
    let mut far = (1..=STEPS).map(|k| site.ends[end] + step * f64::from(k));
    let passed = |at: &f64| section.iter().all(|q| side(surface, site.path.point(*at, *q)) * own.signum() < -MARGIN);
    far.find(passed).ok_or_else(along)
}

/// Where a line of the cross-section comes to a wall, near this end of the edge.
pub(super) fn meets(shapes: &Shapes, topology: &Topology, cut: &Cut, end: usize, face: u32, q: Vec2) -> f64 {
    const STEPS: u32 = 64;
    let site = &cut.site;
    let surface = &shapes.surfaces[topology.faces[face as usize].surface as usize];
    let near = site.ends[end];
    let wide = if matches!(site.path, Path::Circle(_)) { site.at.x } else { 1.0 };
    let step = 2.0 * (cut.reach[0] + cut.reach[1]) / wide / f64::from(STEPS);
    let off = |at: f64| side(surface, site.path.point(at, q));
    for k in 0..STEPS {
        for way in [step, -step] {
            let (mut from, mut to) = (near + way * f64::from(k), near + way * f64::from(k + 1));
            let first = off(from) < 0.0;
            if first == (off(to) < 0.0) {
                continue;
            }
            for _ in 0..60 {
                let middle = (from + to) / 2.0;
                if (off(middle) < 0.0) == first { from = middle } else { to = middle }
            }
            return to;
        }
    }
    near
}

/// A place on the edge near its end.
fn inner(cut: &Cut, end: usize) -> Vec3 {
    let site = &cut.site;
    let whole = site.ends[1] - site.ends[0];
    let step = 0.01 * whole * if end == 0 { 1.0 } else { -1.0 };
    site.path.point(site.ends[end] + step, site.at)
}

fn side(surface: &Surface, p: Vec3) -> f64 {
    surface.nearest(p).distance
}

/// Refuses a body on which the wall and the tool have left a film: a face without an area.
pub(super) fn clean(shapes: &Shapes, body: &Body) -> Result<()> {
    const FILM: f64 = 1e-9;
    if body::topology(shapes, body)?.faces.iter().any(|face| face.area < FILM) {
        return Err(missing("a bevel whose tool ends too near to the points of a round wall"));
    }
    Ok(())
}

/// The tool without what is on the other side of the wall than the edge.
pub(super) fn clipped(
    shapes: &Shapes,
    (body, topology): (&Body, &Topology),
    (cut, end, face): (&Cut, usize, u32),
    tool: &Body,
    air: u32,
) -> Result<Body> {
    let known = &topology.faces[face as usize];
    let surface = &shapes.surfaces[known.surface as usize];
    let (frame, wide, slope) = match surface {
        Surface::Cylinder { frame, radius } => (*frame, *radius, 0.0),
        Surface::Cone { frame, radius, half_angle } => (*frame, *radius, half_angle.tan()),
        _ => return Err(missing("a bevel or rounding that ends at a round wall")),
    };
    /// Points on a border can lie on a facet and beside the wall; there no facet ends.
    const ON: f64 = 1e-7;
    // The facets of the wall lie between these directions, and so do those of the block
    let corners = known.triangles.iter().flat_map(|number| body.mesh.triangles[*number as usize]);
    let mut turns: Vec<f64> = corners
        .map(|point| frame.local(body.mesh.points[point as usize]))
        .filter(|p| (p.x.hypot(p.y) - wide - p.z * slope).abs() < ON)
        .map(|p| p.y.atan2(p.x))
        .collect();
    turns.sort_by(f64::total_cmp);
    turns.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let first = *turns.first().ok_or_else(along)?;
    turns.push(first + TAU);
    let heights = tool.mesh.points.iter().map(|p| frame.local(*p).z);
    let (low, high) = heights.fold((f64::MAX, f64::MIN), |(low, high), z| (low.min(z), high.max(z)));
    let ends = [low - 1.0, high + 1.0];
    let radii = ends.map(|z| wide + z * slope);
    if radii.iter().any(|radius| *radius < MARGIN) {
        return Err(missing("a bevel that ends at a cone near its tip"));
    }
    let most = 2.0 * (1.0 - DISTANCE / radii[0].max(radii[1])).clamp(-1.0, 1.0).acos();
    let mut around = Vec::new();
    for pair in turns.windows(2) {
        let count = ((pair[1] - pair[0]) / most - 1e-6).ceil().max(1.0) as u32;
        around.extend((0..count).map(|k| pair[0] + (pair[1] - pair[0]) * f64::from(k) / f64::from(count)));
    }
    let block = block(&frame, &around, (ends, radii), [known.surface, air])?;
    let work = if side(surface, inner(cut, end)) > 0.0 { body::Work::Cut } else { body::Work::Intersect };
    body::by_tools(shapes, work, &[tool, &block])
}

/// A round block between two heights, with these radii there.
fn block(frame: &Frame, around: &[f64], (ends, radii): ([f64; 2], [f64; 2]), [wall, caps]: [u32; 2]) -> Result<Body> {
    let mut mesh = Mesh::default();
    for (z, radius) in ends.into_iter().zip(radii) {
        mesh.points.extend(around.iter().map(|at| frame.point(Vec3::new(radius * at.cos(), radius * at.sin(), z))));
    }
    let count = around.len() as u32;
    let middle = 2 * count;
    mesh.points.extend(ends.map(|z| frame.point(Vec3::new(0.0, 0.0, z))));
    for k in 0..count {
        let next = (k + 1) % count;
        mesh.triangles.extend([
            [k, next, next + count],
            [k, next + count, k + count],
            [middle, next, k],
            [middle + 1, k + count, next + count],
        ]);
        mesh.surfaces.extend([wall, wall, caps, caps]);
    }
    closed(mesh)
}
