// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surface of straight lines between two edges.

use super::{LOOKS, SAME, at, missing};
use geom::patches::{Pairing, ruled, ruled_to_point};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// Radii and heights that differ by less, in millimetres, are the same.
const CLOSE: f64 = 1e-7;

/// Straight lines from one curve to the other, between places with the same share of their parameters. Both run in the
/// same direction.
pub(super) struct Ribbon<'a> {
    pub near: &'a Segment,
    pub far: End<'a>,
}

/// Where the lines of a ribbon end.
#[derive(Clone, Copy)]
pub(super) enum End<'a> {
    Curve(&'a Segment),
    /// All of them in one point.
    Point(Vec3),
}

impl Ribbon<'_> {
    /// The surface, which holds both curves: a plane, a cylinder or a cone where it is one, otherwise a spline.
    pub fn surface(&self) -> Result<Surface> {
        let curves: Vec<&Segment> = match self.far {
            End::Curve(far) => vec![self.near, far],
            End::Point(_) => vec![self.near],
        };
        for simple in [self.plane(), self.round()].into_iter().flatten() {
            let holds_tip = !matches!(self.far, End::Point(tip) if simple.nearest(tip).distance.abs() >= SAME);
            if holds_tip && holds(&simple, &curves) {
                return Ok(simple);
            }
        }
        let made = match self.far {
            End::Curve(far) => {
                let mixed = is_spline(self.near) != is_spline(far);
                ruled(&even(self.near, mixed)?, &even(far, mixed)?, Pairing::Parameter)
            }
            End::Point(tip) => ruled_to_point(self.near, tip),
        };
        let surface = made.map_err(|why| {
            missing(&format!("straight lines between two edges near {}: {}", at(self.middle()), why.text))
        })?;
        Ok(Surface::Spline(Arc::new(surface)))
    }

    /// Half way between the middles of both curves.
    pub fn middle(&self) -> Vec3 {
        let half = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
        let far = match self.far {
            End::Curve(far) => half(far),
            End::Point(tip) => tip,
        };
        (half(self.near) + far) / 2.0
    }

    /// Does the normal of the surface point away from a direction in the middle?
    pub fn is_flipped(&self, surface: &Surface, outwards: Vec3) -> Result<bool> {
        let foot = surface.nearest(self.middle());
        let own = surface.normal(foot.u, foot.v);
        let own = own.ok_or_else(|| Error::broken("straight lines between two edges without a normal"))?;
        Ok(own.dot(outwards) < 0.0)
    }

    /// The plane through the three places that lie farthest apart.
    fn plane(&self) -> Option<Surface> {
        let first = self.near.start_point();
        let mut places: Vec<Vec3> = places(self.near).collect();
        match self.far {
            End::Curve(far) => places.extend(self::places(far)),
            End::Point(tip) => places.push(tip),
        }
        let second = places.iter().copied().max_by(|a, b| (*a - first).length().total_cmp(&(*b - first).length()))?;
        let across = |p: &Vec3| (second - first).cross(*p - first);
        let third = places.iter().max_by(|a, b| across(a).length().total_cmp(&across(b).length()))?;
        Frame::new(first, across(third), second - first).map(|frame| Surface::Plane { frame })
    }

    /// Around the common axis of two circles.
    fn round(&self) -> Option<Surface> {
        let Curve::Circle { frame, radius } = &self.near.curve else { return None };
        let End::Curve(Segment { curve: Curve::Circle { frame: other, radius: wide }, .. }) = self.far else {
            return None;
        };
        let high = (other.origin - frame.origin).dot(frame.z);
        if high.abs() < CLOSE {
            return None;
        }
        if (wide - radius).abs() < CLOSE {
            return Some(Surface::Cylinder { frame: *frame, radius: *radius });
        }
        Some(Surface::Cone { frame: *frame, radius: *radius, half_angle: ((wide - radius) / high).atan() })
    }
}

fn is_spline(curve: &Segment) -> bool {
    matches!(curve.curve, Curve::Spline(_))
}

/// The curve so that equal shares of its parameter are equal parts of its angle, too: beside a spline that follows the
/// parameter of a circle. A circle written as a spline of its own is not that even.
fn even(curve: &Segment, mixed: bool) -> Result<Segment> {
    if !mixed || !matches!(curve.curve, Curve::Circle { .. } | Curve::Ellipse { .. }) {
        return Ok(curve.clone());
    }
    let place = |share: f64| Ok(curve.curve.point(curve.start + (curve.end - curve.start) * share));
    let spline = Spline::along(1.0, &[], 0.1 * CLOSE, &place)?;
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 })
}

fn places(curve: &Segment) -> impl Iterator<Item = Vec3> {
    (0..=LOOKS).map(|i| curve.curve.point(curve.start + (curve.end - curve.start) * i as f64 / LOOKS as f64))
}

/// Do all these curves lie on a surface?
pub(super) fn holds(surface: &Surface, curves: &[&Segment]) -> bool {
    curves.iter().all(|curve| places(curve).all(|place| surface.nearest(place).distance.abs() < SAME))
}
