// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether frames, curves and surfaces that come from outside are any. Everything else in this crate expects those that
//! pass.

use crate::{Curve, Frame, Segment, Surface};

/// Axes may miss the length 1 and the right angle by this much: numbers that were written with seven digits do.
const ROUNDED: f64 = 1e-6;

/// A piece of a round curve goes around at most so often, as a helix does.
const MOST_TURNS: f64 = 1e5;

impl Frame {
    /// Says what is wrong with a frame: numbers that are none, axes that have not the length 1, are not at right angles
    /// to each other or are left-handed.
    pub fn check(&self) -> Result<(), &'static str> {
        let Frame { origin, x, y, z } = *self;
        if ![origin, x, y, z].iter().all(|part| part.is_finite()) {
            return Err("a part of a frame is infinite or not a number");
        }
        if [x, y, z].iter().any(|axis| (axis.length() - 1.0).abs() > ROUNDED) {
            return Err("an axis of a frame has not the length 1");
        }
        if (x.cross(y) - z).length() > 4.0 * ROUNDED {
            return Err("the axes of a frame are not at right angles, or left-handed");
        }
        Ok(())
    }
}

impl Surface {
    /// Says what is wrong with a surface: its frame, a size that is no number or a radius that is not above 0.
    pub fn check(&self) -> Result<(), &'static str> {
        let (frame, radius, others) = match self {
            Surface::Plane { frame } => (frame, 1.0, [0.0; 2]),
            Surface::Cylinder { frame, radius } | Surface::Sphere { frame, radius } => (frame, *radius, [0.0; 2]),
            Surface::Cone { frame, radius, half_angle } => (frame, 1.0, [*radius, *half_angle]),
            Surface::Torus { frame, major, minor } => (frame, *minor, [*major, 0.0]),
            Surface::Spline(spline) => return spline.check(),
        };
        frame.check()?;
        sizes(&[radius], &others)
    }
}

impl Segment {
    /// The same as `check`, as an error of the kernel: what the functions that return one ask first.
    pub(crate) fn checked(&self) -> num::Result<()> {
        self.check().map_err(num::Error::refused)
    }

    /// Says what is wrong with a piece of a curve: an end that is no number, its frame, or a radius that is not above 0.
    pub fn check(&self) -> Result<(), &'static str> {
        if !(self.start.is_finite() && self.end.is_finite()) {
            return Err("an end of a curve is infinite or not a number");
        }
        let round = matches!(self.curve, Curve::Circle { .. } | Curve::Ellipse { .. });
        if round && (self.end - self.start).abs() > MOST_TURNS * std::f64::consts::TAU {
            return Err("a piece of a circle or an ellipse with more than 100000 turns");
        }
        match &self.curve {
            Curve::Line { origin, direction } if origin.is_finite() && direction.is_finite() => Ok(()),
            Curve::Line { .. } => Err("a part of a line is infinite or not a number"),
            Curve::Circle { frame, radius } => frame.check().and_then(|()| sizes(&[*radius], &[])),
            Curve::Ellipse { frame, major, minor } => frame.check().and_then(|()| sizes(&[*major, *minor], &[])),
            Curve::Spline(_) if self.start == self.end => Err("a piece of a spline without a length"),
            Curve::Spline(spline) => spline.check(),
        }
    }
}

fn sizes(radii: &[f64], others: &[f64]) -> Result<(), &'static str> {
    if !radii.iter().chain(others).all(|size| size.is_finite()) {
        return Err("a size is infinite or not a number");
    }
    if radii.iter().all(|&radius| radius > 0.0) { Ok(()) } else { Err("a radius is not above 0") }
}
