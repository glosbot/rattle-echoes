// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ready shapes: lines, rectangles, polygons, slots, circles, arcs, ellipses and conics from the places by which people
//! give them, and the circles and lines that touch other curves.
//!
//! Every function draws ordinary curves of the drawing, whose neighbours share their points. Lengths are in millimetres,
//! angles in radians, counter-clockwise. After an error the drawing is as it was.

mod figures;
mod rounds;
mod slots;
pub mod touch;

pub use figures::{
    Size, line, line_by_middle, outline, polygon, polygon_on_side, rectangle, rectangle_about, rectangle_turned,
};
pub use rounds::{
    arc, arc_by_centre, arc_onwards, arc_swept, circle, circle_across, circle_through, conic, ellipse, ellipse_between,
    ellipse_swept,
};
pub use slots::{slot, slot_about, slot_along, slot_bent, slot_overall};

use crate::plane::TOUCH;
use crate::{Curve, CurveKind, Drawing};
use num::{Error, Result, Vec3};

/// Draws an ordinary curve and gives its number.
pub(crate) fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

/// Refuses places that are no numbers or lie at different heights.
fn level(places: &[Vec3]) -> Result<()> {
    if places.iter().any(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite())) {
        return Err(Error::refused("a place is not a number"));
    }
    match places.iter().any(|p| (p.z - places[0].z).abs() > TOUCH) {
        true => Err(Error::refused("the places of a flat shape lie at different heights")),
        false => Ok(()),
    }
}

/// Refuses a length that is not above 0. A shape smaller than what counts as one point is none.
fn long(length: f64, what: &str) -> Result<f64> {
    if length > TOUCH && length.is_finite() {
        Ok(length)
    } else {
        Err(Error::refused(format!("{what} of {length} mm")))
    }
}

/// The direction to the left, as long as the given one.
fn left(way: Vec3) -> Vec3 {
    Vec3::new(-way.y, way.x, 0.0)
}

/// The point at an angle on a circle.
fn on_circle(centre: Vec3, radius: f64, angle: f64) -> Vec3 {
    centre + Vec3::new(angle.cos(), angle.sin(), 0.0) * radius
}
