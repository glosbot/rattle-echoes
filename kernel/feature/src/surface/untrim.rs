// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What was trimmed away from a face comes back: its holes, or all of its borders.

use super::parts::{Part, part, tip, walks};
use super::stitch::{joined, place};
use super::trim::CLOSE;
use crate::checks::{finite, known, missing};
use body::faces::Piece;
use body::measure::Patch;
use body::{Body, Mesh, Shapes, Topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// What `untrim` takes away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Untrim<'a> {
    /// All holes of the face.
    Holes,
    /// The holes whose borders are nearest to these points.
    HolesAt(&'a [Vec3]),
    /// All borders. A plane, a cylinder and a cone go on without an end: there the face becomes the smallest piece
    /// between fixed parameters that holds it, a rectangle along x and y of the plane or a part of the wall between two
    /// circles, and `beyond` millimetres more on each of its free sides. A cone ends at its tip. A ball, a ring and a
    /// spline surface come back whole; beyond the end of a spline surface is missing.
    All {
        /// Not below zero.
        beyond: f64,
    },
}

/// Gives a face back what was trimmed away from it. The other faces stay, and the front, too.
///
/// Refused: a solid, a border that another face shares, holes in a face that has none.
pub fn untrim(shapes: &mut Shapes, sheet: &Body, topology: &Topology, face: u32, what: &Untrim) -> Result<Body> {
    known(shapes, Some(sheet), Some(topology))?;
    if sheet.solid {
        return Err(Error::refused("untrim: the faces of a solid have no free borders"));
    }
    let count = topology.faces.len();
    let number = face as usize;
    let Some(face) = topology.faces.get(number) else {
        return Err(Error::refused(format!("untrim: there is no face {face}, the sheet has {count}")));
    };
    let mut parts: Vec<Part> = (0..count).map(|i| part(shapes, sheet, topology, i)).collect();
    let shared: Vec<bool> = walks(topology, face)
        .iter()
        .map(|walk| walk.iter().any(|(edge, _)| topology.edges[*edge as usize].faces.len() > 1))
        .collect();
    let own = &mut parts[number];
    let goes: Vec<bool> = match what {
        Untrim::Holes => face.loops.iter().map(|walk| !walk.outer).collect(),
        Untrim::HolesAt(points) => {
            let mut goes = vec![false; shared.len()];
            for p in *points {
                if !finite(*p) {
                    return Err(Error::argument("untrim: a point is not a number"));
                }
                let far = |border: &Vec<Segment>| {
                    let far = |side: &Segment| (side.curve.point(side.nearest(*p)) - *p).length();
                    border.iter().map(far).fold(f64::INFINITY, f64::min)
                };
                let far: Vec<f64> = own.borders.iter().map(far).collect();
                let best = (0..far.len()).min_by(|a, b| far[*a].total_cmp(&far[*b]));
                match best.filter(|best| !face.loops[*best].outer) {
                    Some(best) => goes[best] = true,
                    None => {
                        let text = format!("untrim: the border nearest to {} is not that of a hole", place(*p));
                        return Err(Error::refused(text));
                    }
                }
            }
            goes
        }
        Untrim::All { .. } => vec![true; shared.len()],
    };
    if !goes.contains(&true) {
        return Err(Error::refused("untrim: the face has no such border"));
    }
    if goes.iter().zip(&shared).any(|(goes, shared)| *goes && *shared) {
        return Err(Error::refused("untrim: another face begins at the border that has to go"));
    }
    if let Untrim::All { beyond } = what {
        if !(*beyond >= 0.0 && beyond.is_finite()) {
            return Err(Error::argument("untrim: the distance beyond the face must be 0 or more"));
        }
        let ranges = Patch::new(shapes, &sheet.mesh, topology, number)?.range()?;
        own.borders = window(&own.surface, ranges, *beyond)?;
        own.tip = tip(&own.surface).filter(|tip| {
            let from = |border: &Segment| (border.curve.point(border.nearest(*tip)) - *tip).length();
            own.borders.len() == 1 && own.borders[0].len() == 1 && own.borders.iter().flatten().all(|b| from(b) > CLOSE)
        });
    } else {
        let mut keep = goes.iter().map(|goes| !goes);
        own.borders.retain(|_| keep.next().unwrap_or(true));
    }
    let mut mesh = Mesh::default();
    for body in joined(shapes, &parts, CLOSE, false)?.bodies {
        let first = mesh.points.len() as u32;
        mesh.points.extend(body.mesh.points);
        mesh.triangles.extend(body.mesh.triangles.into_iter().map(|t| t.map(|corner| corner + first)));
        mesh.surfaces.extend(body.mesh.surfaces);
    }
    Ok(Body { mesh, solid: false })
}

/// The borders of a piece of a surface between fixed parameters, with the piece on their left.
fn window(surface: &Surface, [(u0, u1), (v0, v1)]: [(f64, f64); 2], beyond: f64) -> Result<Vec<Vec<Segment>>> {
    let line = |a: Vec3, b: Vec3| {
        let along = (b - a).unit()?;
        Some(Segment { curve: Curve::Line { origin: a, direction: along }, start: 0.0, end: (b - a).length() })
    };
    let (frame, slope, radius) = match surface {
        Surface::Sphere { .. } | Surface::Torus { .. } => return Ok(Vec::new()),
        Surface::Spline(_) if beyond > 0.0 => return Err(missing("lengthening a spline surface")),
        Surface::Spline(spline) => return Ok(Piece::whole((**spline).clone())?.borders),
        Surface::Plane { .. } => {
            let p = |u: f64, v: f64| surface.point(u, v);
            let (a, b, c, d) = (u0 - beyond, u1 + beyond, v0 - beyond, v1 + beyond);
            let sides = [(p(a, c), p(b, c)), (p(b, c), p(b, d)), (p(b, d), p(a, d)), (p(a, d), p(a, c))];
            return Ok(vec![sides.into_iter().filter_map(|(a, b)| line(a, b)).collect()]);
        }
        Surface::Cylinder { frame, radius } => (frame, 0.0, *radius),
        Surface::Cone { frame, radius, half_angle } => (frame, half_angle.tan(), *radius),
    };
    // Along the wall of a cone a distance is longer than along its axis
    let high = beyond / slope.hypot(1.0);
    let (mut low, mut top) = (v0 - high, v1 + high);
    if slope != 0.0 {
        let tip = -radius / slope;
        if v0 + v1 > 2.0 * tip { low = low.max(tip) } else { top = top.min(tip) }
    }
    let at = |v: f64| radius + slope * v;
    // Behind the tip the parameters run around on the other side
    let ring = |v: f64, from: f64, to: f64| {
        let sign = if at(v) < 0.0 { -1.0 } else { 1.0 };
        let frame = Frame { origin: frame.origin + frame.z * v, x: frame.x * sign, y: frame.y * sign, z: frame.z };
        let is_tip = at(v).abs() < CLOSE;
        (!is_tip).then(|| Segment { curve: Curve::Circle { frame, radius: at(v).abs() }, start: from, end: to })
    };
    let widest = at(low).abs().max(at(top).abs());
    let (from, to) = (u0 - beyond / widest, u1 + beyond / widest);
    if to - from >= TAU - 1e-9 {
        let rims = [ring(low, 0.0, TAU), ring(top, TAU, 0.0)];
        return Ok(rims.into_iter().flatten().map(|rim| vec![rim]).collect());
    }
    let p = |u: f64, v: f64| surface.point(u, v);
    let sides =
        [ring(low, from, to), line(p(to, low), p(to, top)), ring(top, to, from), line(p(from, top), p(from, low))];
    Ok(vec![sides.into_iter().flatten().collect()])
}
