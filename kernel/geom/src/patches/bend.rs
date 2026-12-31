// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How a surface bends at a place.

use crate::{Derivatives, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::FRAC_PI_2;

/// Two main curvatures that differ by a smaller part of the larger one are the same.
const ROUND: f64 = 1e-9;

/// The curvature of a surface at a place, in 1/mm: 1 / radius of the circle that fits best. It is above 0 where the
/// surface bends towards its normal and below 0 where it bends away, as a ball does everywhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// The point itself.
    pub point: Vec3,
    /// The normal, with length 1.
    pub normal: Vec3,
    /// The smallest curvature of all lines through the point, with its sign.
    pub least: f64,
    /// The largest one.
    pub most: f64,
    /// The directions of `least` and `most`, with length 1, at right angles to each other and to the normal. Where the
    /// surface is flat or bends alike in all directions, any two such directions.
    pub ways: [Vec3; 2],
}

impl Bend {
    /// The mean of both main curvatures.
    pub fn mean(&self) -> f64 {
        (self.least + self.most) / 2.0
    }

    /// The product of both main curvatures (Gauss).
    pub fn gauss(&self) -> f64 {
        self.least * self.most
    }

    /// The curvature is the same in all directions.
    pub fn is_round(&self) -> bool {
        self.most - self.least <= ROUND * self.most.abs().max(self.least.abs())
    }

    /// The curvature of the cut along a direction (Euler). Only the part of `way` in the tangent plane counts. `None`
    /// when nothing of it is left.
    pub fn along(&self, way: Vec3) -> Option<f64> {
        let flat = (way - self.normal * way.dot(self.normal)).unit()?;
        let (a, b) = (flat.dot(self.ways[0]), flat.dot(self.ways[1]));
        Some(self.least * a * a + self.most * b * b)
    }
}

/// The curvature of a surface at the parameters u and v. Refused where the surface has no tangent plane or a direction
/// there has no length, as at the tip of a cone or in the pole of a spline surface. At a kink it is that of the piece behind.
pub fn bend(surface: &Surface, u: f64, v: f64) -> Result<Bend> {
    let lost = || Error::refused(format!("the surface has no curvature at u = {u}, v = {v}"));
    surface.check().map_err(Error::refused)?;
    if !(u.is_finite() && v.is_finite()) {
        return Err(lost());
    }
    if let Surface::Sphere { frame, radius } = surface
        && (v.abs() - FRAC_PI_2).abs() < 1e-6
    {
        // In a pole u has no direction
        let normal = surface.normal(u, v).ok_or_else(lost)?;
        let one = (frame.x - normal * normal.dot(frame.x)).unit().ok_or_else(lost)?;
        let least = -1.0 / radius;
        return Ok(Bend { point: surface.point(u, v), normal, least, most: least, ways: [one, normal.cross(one)] });
    }
    let d = surface.derivatives(u, v);
    let normal = surface.normal(u, v).ok_or_else(lost)?;
    from_derivatives(&d, normal).ok_or_else(lost)
}

pub(super) fn from_derivatives(d: &Derivatives, normal: Vec3) -> Option<Bend> {
    // Two directions of length 1 at right angles, and the derivatives along them
    let x = d.u.unit()?;
    let y = normal.cross(x);
    let (one, across, up) = (d.u.length(), d.v.dot(x), d.v.dot(y));
    if up.abs() <= 1e-9 * d.v.length() || !up.is_finite() {
        return None;
    }
    let [l, m, n] = [d.uu, d.uv, d.vv].map(|way| way.dot(normal));
    let xx = l / (one * one);
    let xy = (m / one - across * xx) / up;
    let yy = (n - 2.0 * across * m / one + across * across * xx) / (up * up);
    let (mean, half) = ((xx + yy) / 2.0, (xx - yy) / 2.0);
    let size = half.hypot(xy);
    let turn = xy.atan2(half) / 2.0;
    let (sin, cos) = turn.sin_cos();
    let most = x * cos + y * sin;
    Some(Bend { point: d.point, normal, least: mean - size, most: mean + size, ways: [y * cos - x * sin, most] })
}
