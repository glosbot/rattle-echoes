// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces and edges on splines that are something simpler.

use super::divide::{at_all_tips, check_surfaces};
use super::extent::Laid;
use crate::exact::{Body, Loop};
use crate::faces::borders;
use geom::recognise::{curve, surface_between};
use geom::{Curve, Surface};
use num::{Error, Result};

/// A body whose splines were looked at.
#[derive(Clone, Debug)]
pub struct Recognised {
    /// The same faces and edges, on simpler surfaces and curves where there are any.
    pub body: Body,
    /// The faces that got a simpler surface, each with the largest distance between the two in the part that the face
    /// covers, in millimetres. It is a proven bound and no guess.
    pub faces: Vec<(u32, f64)>,
    /// The same for the edges.
    pub edges: Vec<(u32, f64)>,
}

/// Looks at every spline surface and every spline curve of a body, and puts a plane, a cylinder, a cone, a ball or a ring, a
/// line, a circle or an ellipse in its place where that lies nowhere farther than `within` millimetres from it.
///
/// - Only the part of a surface that its face covers counts.
/// - What is none of them stays as it is, and so does a face or an edge that would no longer fit its corners.
/// - Faces keep their numbers. Neighbours that now lie on one surface are still two faces: `faces::body` makes one of them,
///   `convert::body` keeps both.
/// - For a body that came from another program 0.001 to 0.01 mm are usual; an exact conversion is found with 0.000001.
/// - Refused: a distance that is not above 0.
pub fn recognised(body: &Body, within: f64) -> Result<Recognised> {
    if !(within.is_finite() && within > 0.0) {
        return Err(Error::refused("recognised: the distance has to be above 0"));
    }
    check_surfaces(body)?;
    let mut body = at_all_tips(body)?;
    let loops = borders(&body)?;
    let (mut faces, mut edges) = (Vec::new(), Vec::new());
    let mut changes = Vec::new();
    for (number, face) in body.faces.iter().enumerate() {
        if !matches!(face.surface, Surface::Spline(_)) {
            continue;
        }
        let named = |error: Error| Error { text: format!("face {number}: {}", error.text), ..error };
        let laid = Laid::new(&body, face, &loops[number]).map_err(named)?;
        let [u, v] = laid.range;
        let known = surface_between(&face.surface, (u[0], u[1]), (v[0], v[1]), within).map_err(named)?;
        let Some(known) = known else { continue };
        // Without a border a face is a whole surface
        let is_closed = matches!(known.shape, Surface::Sphere { .. } | Surface::Torus { .. });
        if loops[number].is_empty() && !is_closed {
            continue;
        }
        if let Surface::Torus { major, minor, .. } = known.shape
            && major <= minor
        {
            continue;
        }
        let middle = [(u[0] + u[1]) * 0.5, (v[0] + v[1]) * 0.5];
        let [a, b] = laid.chart.inside(middle);
        let (p, normal) = face.surface.point_and_normal(a, b);
        let foot = known.shape.nearest(p);
        let other = known.shape.normal(foot.u, foot.v);
        let (Some(one), Some(two)) = (normal, other) else { continue };
        let flipped = face.flipped ^ (one.dot(two) < 0.0);
        // A cone goes on behind its tip, so a face around it names it
        let tip = match &known.shape {
            Surface::Cone { frame, radius, half_angle } => {
                let tip = frame.origin - frame.z * (radius / half_angle.tan());
                let is_at = |corner: u32| (body.corners[corner as usize] - tip).length() < 1e-4_f64.max(2.0 * within);
                let ends = |side: &crate::exact::Side| {
                    let edge = &body.edges[side.edge as usize];
                    is_at(edge.start) || is_at(edge.end)
                };
                let on_border = loops[number].iter().flatten().any(ends);
                let inside = laid.chart.tips.iter().any(|own| {
                    let end = laid.range[own.axis];
                    (own.point - tip).length() < 1e-4_f64.max(2.0 * within) && end.contains(&own.at)
                });
                (inside && !on_border).then_some(tip)
            }
            _ => None,
        };
        faces.push((number as u32, known.gap));
        changes.push((number, known.shape, flipped, tip));
    }
    for (number, surface, flipped, tip) in changes {
        body.faces[number].surface = surface;
        body.faces[number].flipped = flipped;
        body.faces[number].loops.retain(|border| matches!(border, Loop::Edges(_)));
        if let Some(tip) = tip {
            body.corners.push(tip);
            let corner = body.corners.len() as u32 - 1;
            body.faces[number].loops.push(Loop::Corner(corner));
        }
    }
    for (number, edge) in body.edges.iter_mut().enumerate() {
        if !matches!(edge.curve.curve, Curve::Spline(_)) {
            continue;
        }
        let Some(known) = curve(&edge.curve, within)? else { continue };
        edge.curve = known.shape;
        edges.push((number as u32, known.gap));
        for (corner, p) in [(edge.start, edge.curve.start_point()), (edge.end, edge.curve.end_point())] {
            body.gap = body.gap.max((body.corners[corner as usize] - p).length());
        }
    }
    Ok(Recognised { body, faces, edges })
}
