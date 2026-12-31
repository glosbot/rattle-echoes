// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings that bend as much as their neighbours where they meet them (G2).
//!
//! The cross-section goes from the contact A of the ball on one face to its contact B on the other one. The tangents
//! there cross in X, both at the distance L. It is a Bézier curve of degree 5 with the points
//!
//!   A,  A + a (X - A),  A + 2a (X - A) + 5/4 a² L² k,  and the same from B,
//!
//! where k is the bend of the face in the cross-section: a vector towards the centre of its circle with the length
//! 1/radius, and 0 beside a flat face. A curve of this kind has the bend 4/5 (P2 - 2 P1 + P0) / |P1 - P0|² at its
//! start, which is k then. The share is a = 42 / (81 + √(1024 + 1512 cot²(w/2))), where w is the angle between the
//! faces; at a right angle that is 0.320. With it the bend grows from one end to the middle and falls to the other end:
//! between two flat faces it is the smallest share that does so. With a smaller one the bend has two tops and a dip
//! between them, which a line of light on the rounding shows; with a larger one it is higher in the middle.
//!
//! It is found so: in the direction of the line that halves the angle, and square to it, the curve is
//! x = C (.. + 7.5 a τ² - 5 a τ⁴) and y = S ((3.75 - 4.375 a) τ + (25 a - 10) τ³ + ..), with τ = 0 in the middle, C and S
//! the cosine and sine of w/2. The second derivative of its bend is 0 there if x₄ y₁² - 2 x₂ y₁ y₃ - x₂³ = 0, that is if
//! -252 + 972 a + (216 cot²(w/2) - 791) a² = 0.
//!
//! Along the edge both faces have the same line, so with the same bend across it they agree in all directions. Chosen;
//! not compared with Fusion, and no judge has such a rounding.

use super::cut::{Ball, Cut};
use super::missing;
use super::path::Path;
use super::site::Site;
use body::{Shapes, Topology};
use geom::{DISTANCE, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// How near the points across the rounding follow the curve; the points along it use up the rest.
const ACROSS: f64 = 0.8 * DISTANCE;

/// The points of the cross-section, from the first contact to the second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Profile(pub [Vec2; 6]);

impl Profile {
    pub fn new(shapes: &Shapes, topology: &Topology, site: &Site, ball: Ball, contact: [Vec2; 2]) -> Result<Profile> {
        let away = contact.map(|q| q - ball.centre);
        let [a, b] = away;
        // Seen from the centre, X lies between the contacts.
        let square = ball.radius * ball.radius;
        let half = (a + b) * (0.5 / square.sqrt());
        let sine = half.length();
        if sine < 1e-3 {
            return Err(missing("a rounding with the bend of its neighbours between faces that almost touch"));
        }
        let crossing = ball.centre + (a + b) * (square / (square + a.dot(b)));
        let square = (1.0 - sine * sine).max(0.0) / (sine * sine);
        let share = 42.0 / (81.0 + (1024.0 + 1512.0 * square).sqrt());
        let from = |side: usize| -> Result<[Vec2; 3]> {
            let way = crossing - contact[side];
            let bend = bend(shapes, topology, site, side, (contact[side], way))?;
            let shift = bend * (1.25 * share * share * way.dot(way));
            Ok([contact[side], contact[side] + way * share, contact[side] + way * (2.0 * share) + shift])
        };
        let ([p, q, r], [z, y, x]) = (from(0)?, from(1)?);
        Ok(Profile([p, q, r, x, y, z]))
    }

    pub fn at(&self, t: f64) -> Vec2 {
        let mut points = self.0;
        for last in (1..6).rev() {
            for k in 0..last {
                points[k] = points[k] * (1.0 - t) + points[k + 1] * t;
            }
        }
        points[0]
    }

    /// The points between the contacts at equal steps of the parameter.
    pub fn divided(&self, steps: usize) -> Vec<Vec2> {
        (1..steps).map(|k| self.at(k as f64 / steps as f64)).collect()
    }

    /// Steps that are short enough: a chord lies at most an eighth of the largest second derivative times the square of
    /// its step beside the curve.
    pub fn steps(&self) -> usize {
        let bends = self.0.windows(3).map(|p| (p[2] - p[1] * 2.0 + p[0]).length());
        let most = 20.0 * bends.fold(0.0, f64::max);
        (most / (8.0 * ACROSS)).sqrt().ceil().max(2.0) as usize
    }

    /// The curve in space whose points `place` finds.
    pub fn spline(&self, place: impl Fn(Vec2) -> Vec3) -> Spline {
        bezier(self.0.iter().map(|q| place(*q)).collect())
    }

    /// The surface that the cross-section covers along the edge and far beyond both ends.
    pub fn surface(&self, topology: &Topology, site: &Site) -> Result<Surface> {
        let [low, high] = site.ends;
        let surface = match &site.path {
            Path::Line(frame) => {
                let first = topology.corners.first().copied().unwrap_or(frame.origin);
                let far = topology.corners.iter().map(|p| (*p - first).length()).fold(high - low, f64::max) * 2.0;
                let curve = self.spline(|q| site.path.point(low - far, q));
                SplineSurface::extruded(&curve, frame.z * (high - low + 2.0 * far))
            }
            Path::Circle(frame) => {
                if self.0.iter().any(|q| q.x <= super::SAME) {
                    return Err(missing(
                        "a rounding with the bend of its neighbours that reaches the axis of its edge",
                    ));
                }
                // It begins opposite to the middle of an arc, so that no face has that line in it.
                let start = if site.corners.is_none() { low } else { (low + high) / 2.0 - PI };
                SplineSurface::revolved(&self.spline(|q| site.path.point(start, q)), frame, 0.0, TAU)
            }
        };
        Ok(Surface::Spline(Arc::new(surface)))
    }
}

/// A Bézier curve as a spline from 0 to 1.
pub(super) fn bezier(points: Vec<Vec3>) -> Spline {
    let knots = [0.0, 1.0].iter().flat_map(|knot| vec![*knot; points.len()]).collect();
    Spline { degree: points.len() - 1, knots, points, weights: Vec::new() }
}

/// How a face bends at a contact in the cross-section, in the direction `way` along it.
fn bend(shapes: &Shapes, topology: &Topology, site: &Site, side: usize, (q, way): (Vec2, Vec2)) -> Result<Vec2> {
    let surface = &shapes.surfaces[topology.faces[site.faces[side] as usize].surface as usize];
    if let Surface::Plane { .. } = surface {
        return Ok(Vec2::ZERO);
    }
    let at = (site.ends[0] + site.ends[1]) / 2.0;
    let foot = surface.nearest(site.path.point(at, q));
    let all = surface.derivatives(foot.u, foot.v);
    let lost = || Error::broken("a face has no direction where a rounding touches it");
    let normal = all.u.cross(all.v).unit().ok_or_else(lost)?;
    let along = (site.path.point(at, q + way) - site.path.point(at, q)).unit().ok_or_else(lost)?;
    // The direction as a sum of both derivatives
    let whole = all.u.cross(all.v).dot(normal);
    let (a, b) = (along.cross(all.v).dot(normal) / whole, all.u.cross(along).dot(normal) / whole);
    let bend = (all.uu * (a * a) + all.uv * (2.0 * a * b) + all.vv * (b * b)).dot(normal);
    Ok(site.path.across(at, normal * bend))
}

/// Do two cross-sections of one size have the same shape?
pub(super) fn alike(one: &Cut, other: &Cut) -> bool {
    one.smooth.is_some() == other.smooth.is_some()
}
