// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces of straight lines.

use super::refit::{even_speed, refused};
use crate::{Segment, Spline, SplineSurface};
use num::{Result, Vec3};

/// Which points of two curves a straight line joins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pairing {
    /// Those with the same share of the parameter. The surface is exact.
    Parameter,
    /// Those with the same share of the length. The curves are written anew for that, each at most so many millimetres
    /// beside the given one.
    Length(f64),
}

/// The surface of straight lines from one curve to the other: u from 0 to 1 along both from their start to their end, v
/// from 0 on the first curve to 1 on the second.
///
/// The curves may touch or have a common end, where the surface then has a tip. When the second runs against the first,
/// the lines cross each other; `facing` turns it. Refused: two equal curves.
pub fn ruled(one: &Segment, two: &Segment, pairing: Pairing) -> Result<SplineSurface> {
    one.check().map_err(refused)?;
    two.check().map_err(refused)?;
    let curves = match pairing {
        Pairing::Parameter => [one.to_spline(), two.to_spline()],
        Pairing::Length(within) => [even_speed(one, within)?, even_speed(two, within)?],
    };
    SplineSurface::through(&curves, true, None, None).map_err(refused)
}

/// The surface of straight lines from a curve to a point: a cone over any curve. u runs along the curve, v from 0 there
/// to 1 in the point.
pub fn ruled_to_point(curve: &Segment, tip: Vec3) -> Result<SplineSurface> {
    curve.check().map_err(refused)?;
    let base = curve.to_spline();
    let point = Spline { points: vec![tip; base.points.len()], ..base.clone() };
    SplineSurface::through(&[base, point], true, None, None).map_err(refused)
}

/// The second curve, turned around when its ends then lie nearer to those of the first.
pub fn facing(one: &Segment, two: &Segment) -> Segment {
    let ways = |a: Vec3, b: Vec3| (a - one.start_point()).length() + (b - one.end_point()).length();
    let (start, end) = (two.start_point(), two.end_point());
    if ways(end, start) < ways(start, end) { two.reversed() } else { two.clone() }
}
