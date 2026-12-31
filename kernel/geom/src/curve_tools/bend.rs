// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How curves and surfaces bend.

use crate::spline::basis::{domain, span, span_before};
use crate::spline::net::Weighted;
use crate::{Curve, Surface};
use num::{Error, Result, Vec3};

/// How a curve bends at a place. Lengths are in millimetres, `curvature` and `twist` in 1/mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveBend {
    /// The place itself.
    pub point: Vec3,
    /// The direction in which the parameter grows, with length 1.
    pub tangent: Vec3,
    /// Square to it, towards the side to which the curve bends. `None` where it is straight.
    pub normal: Option<Vec3>,
    /// 1 / radius, never below 0.
    pub curvature: f64,
    /// How fast the plane of the bend turns around the tangent (torsion), above 0 for a right-handed helix. `None` where
    /// the curve is straight.
    pub twist: Option<f64>,
}

impl CurveBend {
    /// The middle of the circle that touches the curve and bends as it does. `None` where the curve is straight.
    pub fn centre(&self) -> Option<Vec3> {
        self.normal.map(|normal| self.point + normal / self.curvature)
    }
}

/// How a surface bends at a place. A curvature is above 0 when the surface bends towards its normal: a ball, whose normal
/// points outwards, has -1 / radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceBend {
    /// The place itself.
    pub point: Vec3,
    /// The normal, as `Surface::normal` gives it.
    pub normal: Vec3,
    /// The smallest and the largest curvature of all directions, in 1/mm.
    pub curvatures: [f64; 2],
    /// The directions of both, with length 1 and at right angles: the first, the second and the normal are right-handed.
    /// Where all directions bend equally these are any two.
    pub directions: [Vec3; 2],
}

impl SurfaceBend {
    /// The mean curvature, in 1/mm.
    pub fn mean(&self) -> f64 {
        (self.curvatures[0] + self.curvatures[1]) * 0.5
    }

    /// The Gaussian curvature, in 1/mm²: above 0 like a ball, below 0 like a saddle, 0 where it can be unrolled.
    pub fn gauss(&self) -> f64 {
        self.curvatures[0] * self.curvatures[1]
    }

    /// The curvature of the cut along a direction (Euler's formula). `None` for a direction along the normal.
    pub fn along(&self, direction: Vec3) -> Option<f64> {
        let (a, b) = (direction.dot(self.directions[0]), direction.dot(self.directions[1]));
        let square = a * a + b * b;
        if square <= 1e-24 * direction.dot(direction) || square == 0.0 {
            return None;
        }
        Some((self.curvatures[0] * a * a + self.curvatures[1] * b * b) / square)
    }

    /// Whether all directions bend equally, but for a part of 1e-7 of the larger curvature.
    pub fn is_even(&self) -> bool {
        let [least, most] = self.curvatures;
        most - least <= 1e-7 * most.abs().max(least.abs())
    }
}

/// The point and its derivatives by the parameter up to an order. At a knot those of the piece `before` it, or behind it.
pub(crate) fn rising(curve: &Curve, t: f64, before: bool, order: usize) -> Vec<Vec3> {
    let around = |x: Vec3, y: Vec3, origin: Vec3| {
        let turned = |k: usize| {
            // Each derivative is a quarter turn ahead
            let (sin, cos) = t.sin_cos();
            let (cos, sin) = [(cos, sin), (-sin, cos), (-cos, -sin), (sin, -cos)][k % 4];
            x * cos + y * sin + if k == 0 { origin } else { Vec3::ZERO }
        };
        (0..=order).map(turned).collect()
    };
    match curve {
        Curve::Line { .. } => (0..=order).map(|k| if k < 3 { curve.derivatives(t)[k] } else { Vec3::ZERO }).collect(),
        Curve::Circle { frame, radius } => around(frame.x * *radius, frame.y * *radius, frame.origin),
        Curve::Ellipse { frame, major, minor } => around(frame.x * *major, frame.y * *minor, frame.origin),
        Curve::Spline(spline) => {
            let (knots, p) = (&spline.knots, spline.degree);
            let s = if before && t > domain(knots, p).0 { span_before(knots, p, t) } else { span(knots, p, t) };
            let width = knots[s + 1] - knots[s];
            let share = (t - knots[s]) / width;
            // The derivatives of the points times their weights, from differences of the points of this step
            let mut net = spline.rows().step(s);
            let mut own: Vec<Weighted> = Vec::with_capacity(order + 1);
            let mut factor = 1.0;
            for k in 0..=order {
                if k > p {
                    own.push(Weighted::ZERO);
                    continue;
                }
                let mut row = net.clone();
                for level in 1..row.len() {
                    for i in 0..row.len() - level {
                        row[i] = row[i].towards(row[i + 1], share);
                    }
                }
                own.push(Weighted::ZERO.add(row[0], factor));
                net = net.windows(2).map(|pair| pair[1].add(pair[0], -1.0)).collect();
                factor *= (p - k) as f64 / width;
            }
            let mut result: Vec<Vec3> = Vec::with_capacity(order + 1);
            for k in 0..=order {
                let mut sum = own[k].p;
                let mut choices = 1.0;
                for i in 1..=k {
                    choices *= (k + 1 - i) as f64 / i as f64;
                    sum = sum - result[k - i] * (choices * own[i].w);
                }
                result.push(sum / own[0].w);
            }
            result
        }
    }
}

impl Curve {
    /// The point and its derivatives by the parameter, up to any order. At a kink those of the piece behind it.
    pub fn all_derivatives(&self, t: f64, order: usize) -> Vec<Vec3> {
        rising(self, t, false, order)
    }

    /// How the curve bends at a parameter; at a kink the piece behind it. An error where it stands still.
    pub fn bend(&self, t: f64) -> Result<CurveBend> {
        if !t.is_finite() {
            return Err(Error::refused(format!("{t} is no place of a curve")));
        }
        let d = rising(self, t, false, 3);
        let speed = d[1].length();
        let tangent = d[1].unit().filter(|_| speed.is_finite() && speed > 1e-12);
        let tangent = tangent.ok_or_else(|| Error::refused("the curve stands still here and has no direction"))?;
        let across = d[1].cross(d[2]);
        let curvature = across.length() / (speed * speed * speed);
        // Rounding bends a straight curve by about this much
        let is_straight = !(across.length() > 1e-13 * speed * d[2].length() && curvature > 1e-14);
        if is_straight {
            return Ok(CurveBend { point: d[0], tangent, normal: None, curvature: 0.0, twist: None });
        }
        let normal = across.cross(tangent).unit();
        let twist = across.dot(d[3]) / across.dot(across);
        Ok(CurveBend { point: d[0], tangent, normal, curvature, twist: Some(twist) })
    }
}

impl Surface {
    /// How the surface bends at a place. An error where it has no normal, as at the tip of a cone. In a pole of a spline
    /// surface, where a whole side is one point, the bend is that of a place a ten thousandth of the parameters beside it.
    pub fn bend(&self, u: f64, v: f64) -> Result<SurfaceBend> {
        let bend = |point, normal: Vec3, first: Vec3, curvatures: [f64; 2]| {
            let ([low, high], two) = (curvatures, normal.cross(first));
            // The smaller one first
            if low <= high {
                SurfaceBend { point, normal, curvatures, directions: [first, two] }
            } else {
                SurfaceBend { point, normal, curvatures: [high, low], directions: [two, -first] }
            }
        };
        self.check().map_err(Error::refused)?;
        if !(u.is_finite() && v.is_finite()) {
            return Err(Error::refused(format!("u = {u}, v = {v} is no place of a surface")));
        }
        let lost = || Error::refused("the surface has no normal here");
        let (point, normal) = self.point_and_normal(u, v);
        let normal = normal.ok_or_else(lost)?;
        match self {
            Surface::Plane { frame } => return Ok(bend(point, normal, frame.x, [0.0; 2])),
            // At a pole u has no direction
            Surface::Sphere { frame, radius } => {
                let first = frame.y * u.cos() - frame.x * u.sin();
                return Ok(bend(point, normal, first, [-1.0 / radius; 2]));
            }
            _ => {}
        }
        let mut d = self.derivatives(u, v);
        // How long u and v are, so that a side with few or many parameters is not taken for a point
        let sizes = match self {
            Surface::Spline(spline) => [spline.domain_u(), spline.domain_v()].map(|(first, last)| last - first),
            _ => [1.0; 2],
        };
        let is_point = |one: f64, two: f64| match self {
            Surface::Spline(_) => !(one > 1e-9 * two),
            _ => !(one > 1e-12),
        };
        let is_lost = |d: &crate::Derivatives| {
            let (one, two) = (d.u.length() * sizes[0], d.v.length() * sizes[1]);
            let across = d.u.cross(d.v).length();
            !(across * sizes[0] * sizes[1] > 1e-7 * one * two) || is_point(one, two) || is_point(two, one)
        };
        if is_lost(&d) {
            let Surface::Spline(spline) = self else { return Err(lost()) };
            // A side that is only a point: what the surface tends to there, seen from beside it
            let ((a, b), (c, e)) = (spline.domain_u(), spline.domain_v());
            let step = 1e-4;
            let into = |t: f64, low: f64, high: f64| t + (high - low) * if t - low < high - t { step } else { -step };
            d = self.derivatives(into(u, a, b), into(v, c, e));
            if is_lost(&d) {
                return Err(lost());
            }
        }
        // Behind the tip of a cone u x v points the other way
        let there = d.u.cross(d.v).unit().ok_or_else(lost)?;
        let there = if there.dot(normal) < 0.0 { -there } else { there };
        // The two fundamental forms, with the first axis along u
        let (e, f, g) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
        let (l, m, n) = (d.uu.dot(there), d.uv.dot(there), d.vv.dot(there));
        let one = d.u / e.sqrt();
        let across = d.v - d.u * (f / e);
        let height = (g - f * f / e).sqrt();
        // The bends along the axes u and across it, and the mixed one
        let a = l / e;
        let b = (m - f * a) / (e.sqrt() * height);
        let c = (n - 2.0 * f * m / e + f * f * a / e) / (height * height);
        let turn = if (b == 0.0) && a == c { 0.0 } else { 0.5 * (2.0 * b).atan2(a - c) };
        let (sin, cos) = turn.sin_cos();
        let first = one * cos + across * (sin / height);
        let half = ((a - c) * 0.5).hypot(b);
        let mean = (a + c) * 0.5;
        // The turn leads to the larger one; square to it lies the smaller one
        Ok(SurfaceBend {
            point,
            normal,
            curvatures: [mean - half, mean + half],
            directions: [first.cross(there), first],
        })
    }
}
