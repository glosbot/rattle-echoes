// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! All faces and edges as splines, and as Bezier patches.

use super::divide::{Divided, Division, at_all_tips, check_surfaces, divided, piece};
use super::extent::Laid;
use super::grid::without_rest;
use crate::exact::{Body, Loop};
use crate::faces::borders;
use geom::patches::as_spline;
use geom::{Curve, Segment, Surface};
use num::{Error, Result};
use std::sync::Arc;

/// The body with every face on a spline surface and every edge on a spline curve, exactly: planes, cylinders, cones, balls
/// and rings become rational splines of degree 1 and 2, which are these shapes without any error.
///
/// Each new surface ends where its face does, a little rounding aside; one that goes all around closes in a seam. The surfaces
/// and curves that are splines already stay as they are. The faces keep their numbers, their sides and their borders. Give
/// the result to `convert::body`: `faces::body` would make planes of its flat faces again.
///
/// `Missing`: rings that go through their own middle.
pub fn splines(body: &Body) -> Result<Body> {
    check_surfaces(body)?;
    let mut body = at_all_tips(body)?;
    let loops = borders(&body)?;
    let mut surfaces = Vec::with_capacity(body.faces.len());
    for (number, face) in body.faces.iter().enumerate() {
        if let Surface::Spline(_) = face.surface {
            surfaces.push(face.surface.clone());
            continue;
        }
        let named = |error: Error| Error { text: format!("face {number}: {}", error.text), ..error };
        let laid = Laid::new(&body, face, &loops[number]).map_err(named)?;
        let [u, v] = laid.range;
        let spline = as_spline(&face.surface, (u[0], u[1]), (v[0], v[1])).map_err(named)?;
        surfaces.push(Surface::Spline(Arc::new(spline)));
    }
    for (face, surface) in body.faces.iter_mut().zip(surfaces) {
        // The tip of a cone is now an end of the surface: a border around it says all
        if !matches!(face.surface, Surface::Spline(_)) {
            face.loops.retain(|border| matches!(border, Loop::Edges(_)));
        }
        face.surface = surface;
    }
    for edge in &mut body.edges {
        if !matches!(edge.curve.curve, Curve::Spline(_)) {
            let spline = edge.curve.to_spline();
            let (start, end) = spline.domain();
            edge.curve = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
        }
    }
    Ok(without_rest(body))
}

/// The body with every face on one Bezier patch, exactly: a spline surface without inner knots. The surfaces are those of
/// `splines`, divided at all of their knots, and a face that covers several patches becomes as many faces.
///
/// An edge between two patches of one face is a Bezier curve, too. Other edges are splines as `splines` makes them, divided
/// where a patch ends.
pub fn beziers(body: &Body) -> Result<Divided> {
    let Divided { mut body, from } = divided(&splines(body)?, Division::Knots)?;
    let loops = borders(&body)?;
    let mut surfaces = Vec::with_capacity(body.faces.len());
    for (face, loops) in body.faces.iter().zip(&loops) {
        let Surface::Spline(spline) = &face.surface else {
            return Err(Error::broken("a face that did not become a spline"));
        };
        let laid = Laid::new(&body, face, loops)?;
        let middle = laid.chart.inside(laid.range.map(|own| (own[0] + own[1]) * 0.5));
        let between = |knots: &[f64], (first, last): (f64, f64), at: f64| {
            let low = knots.iter().copied().filter(|knot| *knot <= at && *knot < last).fold(first, f64::max);
            let high = knots.iter().copied().filter(|knot| *knot > low).fold(last, f64::min);
            (low, high)
        };
        let u = between(&spline.knots_u, spline.domain_u(), middle[0]);
        let v = between(&spline.knots_v, spline.domain_v(), middle[1]);
        surfaces.push(piece(spline, u, v));
    }
    for (face, surface) in body.faces.iter_mut().zip(surfaces) {
        face.surface = surface;
    }
    Ok(Divided { body, from })
}
