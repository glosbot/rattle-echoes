// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round and flat surfaces as splines.

use super::refit::refused;
use crate::{SplineSurface, Surface};
use num::{Error, Result};
use std::f64::consts::TAU;

/// A piece of any surface as a spline surface, exactly, with its normal on the same side. The range of u and v is the
/// given one, each first number below its second. Along a line they mean the same as before; along an arc they are the
/// angle at the ends of each quarter, and nearly the angle between them.
///
/// Refused: a range that is empty or longer than a turn, a sphere beyond its poles, a spline surface beyond its end.
pub fn as_spline(surface: &Surface, u: (f64, f64), v: (f64, f64)) -> Result<SplineSurface> {
    surface.check().map_err(refused)?;
    let rises = |(from, to): (f64, f64)| (to - from).is_finite() && from < to;
    if !rises(u) || !rises(v) {
        return Err(Error::refused("a piece of a surface needs a rising range in both directions"));
    }
    if let Surface::Spline(spline) = surface {
        let inside = |(from, to): (f64, f64), (first, last): (f64, f64)| first <= from && to <= last;
        if !inside(u, spline.domain_u()) || !inside(v, spline.domain_v()) {
            return Err(Error::refused("a piece beyond the end of a spline surface; `extended` makes it longer"));
        }
        return Ok(spline.piece(u, v));
    }
    if let Surface::Plane { .. } = surface {
        let points = [(u.0, v.0), (u.0, v.1), (u.1, v.0), (u.1, v.1)].map(|(u, v)| surface.point(u, v));
        let knots = |(from, to): (f64, f64)| vec![from, from, to, to];
        return Ok(SplineSurface {
            degree_u: 1,
            degree_v: 1,
            knots_u: knots(u),
            knots_v: knots(v),
            points: points.to_vec(),
            weights: Vec::new(),
        });
    }
    let frame = match surface {
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => frame,
        Surface::Sphere { frame, .. } => {
            let pole = TAU / 4.0 + 1e-12;
            if v.0 < -pole || v.1 > pole {
                return Err(Error::refused("a piece of a sphere beyond its pole"));
            }
            frame
        }
        Surface::Torus { frame, .. } => {
            if v.1 - v.0 > TAU + 1e-12 {
                return Err(Error::refused("a piece that covers itself: more than one turn"));
            }
            frame
        }
        Surface::Plane { .. } | Surface::Spline(_) => return Err(Error::broken("a surface that is done already")),
    };
    if u.1 - u.0 > TAU + 1e-12 {
        return Err(Error::refused("a piece that covers itself: more than one turn"));
    }
    let mut line = surface.line_at_u(u.0, v).to_spline();
    if let Surface::Cone { .. } = surface {
        // The parameter of its lines is their length
        line.knots = vec![v.0, v.0, v.1, v.1];
    }
    let mut result = SplineSurface::revolved(&line, frame, 0.0, u.1 - u.0);
    let count = result.knots_u.len();
    for (i, knot) in result.knots_u.iter_mut().enumerate() {
        *knot = if i + 3 >= count { u.1 } else { *knot + u.0 };
    }
    result.check().map_err(refused)?;
    Ok(result)
}
