// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces that run beside another one at the same distance everywhere.

use crate::{Frame, Surface};
use num::{Error, Result};
use std::sync::Arc;

/// A radius below this, in millimetres, is none: the distance at which two surfaces count as the same one.
const LEAST_RADIUS: f64 = 1e-6;

/// The surface beside another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Parallel {
    /// Its normal points to the same side as that of the surface it was made from.
    pub surface: Surface,
    /// The largest distance, in millimetres, that was measured between it and the true parallel surface; 0 where it is
    /// the true one.
    pub gap: f64,
}

impl Surface {
    /// The surface that lies `distance` millimetres from this one, on the side of the normal; below 0 on the other
    /// side. Planes, cylinders, cones, spheres and tori have an exact one of the same kind. A spline surface has none that
    /// is a spline; it gets one of degree 5 that lies within `limit` millimetres of the true one, and `gap` says how far
    /// it does. That is measured at 25 places of each of its pieces.
    ///
    /// `range` holds the least and the largest u and v of the part that is needed; that is the whole domain of a new
    /// spline surface. Places with the same u and v lie opposite each other, except on a cone, whose origin moves along
    /// its axis.
    ///
    /// Refused where there is none: a cylinder, ball or tube whose radius reaches 0, and a ring that would close over
    /// its axis in the range. A cone always has one; its tip moves along the axis, and what has a radius there now may
    /// lie behind the tip afterwards. A spline surface folds over itself where it bends towards the side of the new
    /// surface with a radius that the distance reaches: that is looked for in the whole range, and 0.01 of each radius
    /// has to be left. One with a crease is not covered.
    pub fn parallel(&self, distance: f64, range: [(f64, f64); 2], limit: f64) -> Result<Parallel> {
        self.check().map_err(Error::refused)?;
        let numbers = range.iter().flat_map(|(low, high)| [*low, *high]).chain([distance]);
        if !numbers.into_iter().all(f64::is_finite) {
            return Err(Error::refused("a parallel surface needs a finite distance and a finite range"));
        }
        let gone = |what: &str, radius: f64| {
            let side = if distance < 0.0 { "inside" } else { "outside" };
            let away = distance.abs();
            Error::refused(format!("{what} with the radius {radius} mm has no parallel surface {away} mm {side}"))
        };
        let surface = match self {
            Surface::Plane { frame } => Surface::Plane { frame: along(frame, distance) },
            Surface::Cylinder { frame, radius } => {
                let moved = radius + distance;
                if moved < LEAST_RADIUS {
                    return Err(gone("a cylinder", *radius));
                }
                Surface::Cylinder { frame: *frame, radius: moved }
            }
            Surface::Sphere { frame, radius } => {
                let moved = radius + distance;
                if moved < LEAST_RADIUS {
                    return Err(gone("a ball", *radius));
                }
                Surface::Sphere { frame: *frame, radius: moved }
            }
            Surface::Torus { frame, major, minor } => {
                let moved = minor + distance;
                if moved < LEAST_RADIUS {
                    return Err(gone("a tube", *minor));
                }
                // Distances from the axis over the range; they may touch it, but not change sides
                let (least, most) = cosines(range[1]);
                let (from, to) = (major + minor * least, major + minor * most);
                let crosses = if from + to >= 0.0 { major + moved * least < 0.0 } else { major + moved * most > 0.0 };
                if crosses {
                    return Err(Error::refused(format!(
                        "a ring with the radii {major} and {minor} mm closes over its axis {distance} mm farther out"
                    )));
                }
                Surface::Torus { frame: *frame, major: *major, minor: moved }
            }
            Surface::Cone { frame, radius, half_angle } => cone(frame, *radius, *half_angle, distance, range[1])?,
            Surface::Spline(spline) => {
                if !(limit > 0.0) {
                    return Err(Error::argument("a surface beside a spline surface needs a limit above 0"));
                }
                let (surface, gap) = spline.beside(distance, range, limit)?;
                return Ok(Parallel { surface: Surface::Spline(Arc::new(surface)), gap });
            }
        };
        Ok(Parallel { surface, gap: 0.0 })
    }
}

fn along(frame: &Frame, height: f64) -> Frame {
    Frame { origin: frame.origin + frame.z * height, ..*frame }
}

/// The least and the largest cosine between two angles.
fn cosines((low, high): (f64, f64)) -> (f64, f64) {
    use std::f64::consts::{PI, TAU};
    let holds = |angle: f64| angle + ((low - angle) / TAU).ceil() * TAU <= high;
    let ends = (low.cos().min(high.cos()), low.cos().max(high.cos()));
    (if holds(PI) { -1.0 } else { ends.0 }, if holds(0.0) { 1.0 } else { ends.1 })
}

/// The cone beside a cone, with its origin at the end of the range that is farther from the tip.
fn cone(frame: &Frame, radius: f64, half_angle: f64, distance: f64, (low, high): (f64, f64)) -> Result<Surface> {
    let out = |v: f64| radius + v * half_angle.tan();
    let far = if out(low).abs() >= out(high).abs() { low } else { high };
    // Behind the tip the normal is turned round, so that side is seen as a cone of its own
    let (frame, wide, half_angle) = if out(far) < 0.0 {
        (Frame { x: -frame.x, y: -frame.y, ..*frame }, -out(far), -half_angle)
    } else {
        (*frame, out(far), half_angle)
    };
    let (mut height, mut moved) = (far, wide + distance / half_angle.cos());
    if moved < LEAST_RADIUS {
        // The tip has passed this height. Farther along the axis the cone is as wide as it was here
        height += (wide - moved) / half_angle.tan();
        moved = wide;
    }
    if !height.is_finite() || moved < LEAST_RADIUS {
        return Err(Error::refused(format!(
            "a cone with the radius {wide} mm has no parallel surface at {distance} mm"
        )));
    }
    Ok(Surface::Cone { frame: along(&frame, height), radius: moved, half_angle })
}
