// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Boxes, cylinders, cones, balls and rings.
//!
//! Sizes and places that are not finite, or 1e9 mm and more, are an argument error.
//!
//! The parts of round bodies are measured in a frame: its z is the axis, and angles count from its x axis, right-handed
//! around z, in radians. A part of a whole turn is the whole body, without a seam. An angle that leaves less than
//! 1e-6 mm of material or of gap at the widest place is refused.

mod cone_slice;
mod elliptical;
mod half_space;
mod pyramid;
mod sphere_part;
mod torus_slice;
mod twisted;
mod wedge;

pub use cone_slice::cone_slice;
pub use elliptical::elliptical_cone;
pub use half_space::half_space;
pub use pyramid::pyramid;
pub use sphere_part::sphere_part;
pub use torus_slice::{torus_part, torus_slice};
pub use twisted::twisted_wedge;
pub use wedge::{Wedge, wedge};

use crate::checks::{finite, is_left_handed, sized};
use crate::outline::SAME;
use crate::turned::turned;
use crate::{Axis, Extrude, extrude};
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};

/// Angles this close to a whole turn, in radians, are one. `revolve` has the same limit.
const WHOLE: f64 = 1e-9;

/// One end of a cylinder or cone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    /// On the axis, in millimetres.
    pub centre: Vec3,
    /// In millimetres. 0 is the tip of a cone.
    pub radius: f64,
}

/// A box whose middle is the origin of a frame. `size` holds its lengths in millimetres along x, y and z; each is above
/// 1e-6. Refused in a left-handed frame.
pub fn cuboid(shapes: &mut Shapes, place: &Frame, size: Vec3) -> Result<Body> {
    let Vec3 { x, y, z } = place.origin;
    sized("a box", &[size.x, size.y, size.z, x, y, z])?;
    if !(size.x > SAME && size.y > SAME && size.z > SAME) {
        return Err(Error::refused(format!("a box of {} x {} x {} mm", size.x, size.y, size.z)));
    }
    let (x, y, height) = (size.x / 2.0, size.y / 2.0, size.z / 2.0);
    let borders = [polygon(&[(-x, -y), (x, -y), (x, y), (-x, y)])];
    extrude(
        shapes,
        &Extrude { place: *place, borders: &borders, start: -height, end: height, taper: [0.0; 2], solid: true },
    )
}

/// A cylinder, or a cone when the radii differ. Refused when both ends lie in the same place or both radii are 0.
pub fn cone(shapes: &mut Shapes, bottom: End, top: End) -> Result<Body> {
    for End { centre, radius } in [bottom, top] {
        sized("a cone", &[centre.x, centre.y, centre.z, radius])?;
    }
    let (axis, radii) = (top.centre - bottom.centre, [bottom.radius, top.radius]);
    let height = axis.length();
    let fits = height > SAME && radii.iter().all(|r| *r == 0.0 || *r > SAME) && radii != [0.0, 0.0];
    let around = Frame::around(bottom.centre, axis).filter(|_| fits);
    let around = around.ok_or_else(|| {
        Error::refused(format!("a cone {height} mm high with the radii {} mm and {} mm", radii[0], radii[1]))
    })?;
    let mut corners = vec![(0.0, 0.0), (radii[0], 0.0), (radii[1], height), (0.0, height)];
    corners.dedup();
    turned(shapes, &around, &[polygon(&corners)], None, true)
}

/// A ball. Its radius is above 1e-6 mm.
pub fn sphere(shapes: &mut Shapes, centre: Vec3, radius: f64) -> Result<Body> {
    sized("a sphere", &[centre.x, centre.y, centre.z, radius])?;
    if radius <= SAME {
        return Err(Error::refused(format!("a sphere with the radius {radius} mm")));
    }
    let round = Segment { start: -FRAC_PI_2, end: FRAC_PI_2, ..circle(0.0, radius) };
    let border = vec![(0, round), (1, line((0.0, radius), (0.0, -radius)))];
    turned(shapes, &Frame { origin: centre, ..Frame::WORLD }, &[border], None, true)
}

/// A ring around an axis: `major` runs from the axis to the middle of the tube, `minor` is the radius of the tube, both
/// in millimetres. Refused when the tube reaches the axis.
pub fn torus(shapes: &mut Shapes, axis: &Axis, major: f64, minor: f64) -> Result<Body> {
    sized("a torus", &[axis.origin.x, axis.origin.y, axis.origin.z, major, minor])?;
    let around = Frame::around(axis.origin, axis.direction).filter(|_| minor > SAME);
    let around = around.filter(|_| major - minor > SAME);
    let around = around.ok_or_else(|| Error::refused(format!("a torus with the radii {major} mm and {minor} mm")))?;
    turned(shapes, &around, &[vec![(0, circle(major, minor))]], None, true)
}

/// Refuses sizes that nobody can compute with, and frames that are no place for a solid. `what` begins the text.
fn check(what: &str, place: &Frame, sizes: &[f64]) -> Result<()> {
    let Vec3 { x, y, z } = place.origin;
    sized(what, &[sizes, &[x, y, z]].concat())?;
    if ![place.x, place.y, place.z].into_iter().all(finite) {
        return Err(Error::argument(format!("{what} in a frame whose axes are not finite")));
    }
    if is_left_handed(place) {
        return Err(Error::argument(format!("{what} in a left-handed frame would be turned inside out")));
    }
    Ok(())
}

/// The angles for `turned`: none for a whole turn. `radius` is the farthest place from the axis.
fn turn(what: &str, angle: f64, radius: f64) -> Result<Option<(f64, f64)>> {
    if !(angle * radius > SAME && angle < TAU + WHOLE) {
        return Err(Error::refused(format!("{what} of {angle} radians; it must be above 0 and at most a turn")));
    }
    if angle > TAU - WHOLE {
        return Ok(None);
    }
    let gap = (TAU - angle) * radius;
    if gap <= SAME {
        return Err(Error::refused(format!("{what} of {angle} radians, which leaves a gap of only {gap} mm")));
    }
    Ok(Some((0.0, angle)))
}

fn line(a: (f64, f64), b: (f64, f64)) -> Segment {
    let origin = Vec3::new(a.0, a.1, 0.0);
    let way = Vec3::new(b.0, b.1, 0.0) - origin;
    let direction = way.unit().expect("the callers have checked that no two corners are the same");
    Segment { curve: Curve::Line { origin, direction }, start: 0.0, end: way.length() }
}

fn circle(x: f64, radius: f64) -> Segment {
    let frame = Frame { origin: Vec3::X * x, ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU }
}

pub(crate) fn polygon(corners: &[(f64, f64)]) -> Border {
    (0..corners.len()).map(|i| (i as u32, line(corners[i], corners[(i + 1) % corners.len()]))).collect()
}
