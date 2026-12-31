// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves of a plane wrapped around a cylinder or a cone, like a label around a bottle.

use super::{smooth, unfollowed};
use crate::checks::{in_reach, sound_place};
use body::{Body, Piece, Shapes, Topology, Trimmed, Wire, by_parts, together};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Result, Vec3};

/// How far a plane may lean against the surface, as a sine: 1e-6 mm on 1 mm.
const LEVEL: f64 = 1e-6;

/// How the plane lies on the surface before it is bent.
struct Sheet {
    frame: Frame,
    /// Out of the axis to the line where the plane touches, and around from there.
    out: Vec3,
    around: Vec3,
    shape: Shape,
}

enum Shape {
    Cylinder {
        radius: f64,
    },
    /// The tip, the direction out of the plane, the sine and the cosine of the half angle, and on which side of the tip
    /// the face lies.
    Cone {
        tip: Vec3,
        normal: Vec3,
        sine: f64,
        cosine: f64,
        side: f64,
    },
}

/// Wraps curves of the plane z = 0 of a frame around a cylindrical or conical face without stretching them: lengths and
/// angles stay as they are in the plane. Curves beside the plane are taken there first, square to it.
///
/// The plane has to stand like a sheet of paper that touches the surface along one line, before it or behind it; where it
/// touches everything keeps its place. On a cylinder the side counts on which the origin of the frame lies.
///
/// The answer holds what lies on the face, in wires; a curve that reaches beyond its border is cut there, and one that goes
/// around more than once is wrapped more than once. Circles and straight lines along the axis are exact, all others are
/// splines of degree 3 at most 1e-6 mm beside the true curve.
///
/// Refused for a face that is not round in one direction only, for a plane that leans against it, and for a curve through
/// the tip of a cone.
pub fn wrap_on(
    shapes: &Shapes,
    (body, topology): (&Body, &Topology),
    face: u32,
    curves: &[Segment],
    place: &Frame,
) -> Result<Vec<Wire>> {
    sound_place("wrap_on", place)?;
    if !curves.iter().all(in_reach) {
        return Err(Error::argument("wrap_on: a curve with numbers that are not finite or beyond 1e9 mm"));
    }
    let trimmed = Trimmed::new(shapes, body, topology, Some(&[face]))?;
    let centre = topology.faces[face as usize].centre;
    let sheet = Sheet::new(trimmed.surface(face), place, centre)?;
    let mut pieces = Vec::new();
    for curve in curves {
        for part in smooth(curve)? {
            let at = |t: f64| sheet.wrapped(part.curve.point(t));
            let found = by_parts(&at, &stops(&part)).ok_or_else(|| unfollowed(part.start_point()))?;
            let own = trimmed.on_face(face, &found)?;
            pieces.extend(own.into_iter().map(|curve| Piece { curve, faces: vec![face], others: Vec::new() }));
        }
    }
    Ok(together(pieces, Vec::new()).wires)
}

/// Where a curve begins, where its bend can jump, and where it ends.
fn stops(part: &Segment) -> Vec<f64> {
    let (low, high) = (part.start.min(part.end), part.start.max(part.end));
    let mut stops = vec![low];
    if let Curve::Spline(spline) = &part.curve {
        // Knots as close together as this part of the curve are one
        let near = 1e-6 * (high - low);
        for &knot in spline.knots.iter().filter(|&&knot| knot < high - near) {
            if knot > stops[stops.len() - 1] + near {
                stops.push(knot);
            }
        }
    }
    stops.push(high);
    if part.start > part.end {
        stops.reverse();
    }
    stops
}

impl Sheet {
    fn new(surface: &Surface, place: &Frame, centre: Vec3) -> Result<Sheet> {
        let leans = || Error::refused("a plane that is wrapped around a face has to touch it along a line");
        let level = |frame: &Frame| place.z - frame.z * place.z.dot(frame.z);
        match surface {
            Surface::Cylinder { frame, radius } => {
                if place.z.dot(frame.z).abs() > LEVEL {
                    return Err(leans());
                }
                let out = level(frame).unit().ok_or_else(leans)?;
                let side = (place.origin - frame.origin).dot(out);
                if side.abs() <= LEVEL * radius {
                    return Err(Error::refused(
                        "a plane through the axis of a cylinder does not say to which side it wraps",
                    ));
                }
                let out = out * side.signum();
                Ok(Sheet { frame: *frame, out, around: frame.z.cross(out), shape: Shape::Cylinder { radius: *radius } })
            }
            Surface::Cone { frame, radius, half_angle } => {
                let (sine, cosine) = half_angle.sin_cos();
                let lean = place.z.dot(frame.z);
                // The normal of the cone is out cos - z sin
                let normal = if lean * sine > 0.0 { -place.z } else { place.z };
                if (lean.abs() - sine.abs()).abs() > LEVEL {
                    return Err(leans());
                }
                let out = (normal - frame.z * normal.dot(frame.z)).unit().ok_or_else(leans)?;
                let tip = frame.origin - frame.z * (radius / half_angle.tan());
                let side = (centre - tip).dot(frame.z).signum();
                let normal = out * cosine - frame.z * sine;
                let shape = Shape::Cone { tip, normal, sine, cosine, side };
                Ok(Sheet { frame: *frame, out, around: frame.z.cross(out), shape })
            }
            _ => Err(Error::refused("a curve can only be wrapped around a cylinder or a cone")),
        }
    }

    fn wrapped(&self, p: Vec3) -> Option<Vec3> {
        let turned = |angle: f64| self.out * angle.cos() + self.around * angle.sin();
        match self.shape {
            Shape::Cylinder { radius } => {
                let way = p - self.frame.origin;
                let angle = way.dot(self.around) / radius;
                Some(self.frame.origin + self.frame.z * way.dot(self.frame.z) + turned(angle) * radius)
            }
            Shape::Cone { tip, normal, sine, cosine, side } => {
                let way = (p - tip) - normal * (p - tip).dot(normal);
                let far = way.length();
                let line = (self.out * sine + self.frame.z * cosine) * side;
                if far <= 1e-6 {
                    return None;
                }
                let angle = way.dot(self.around).atan2(way.dot(line)) / sine.abs();
                Some(tip + (turned(angle) * sine + self.frame.z * cosine) * (side * far))
            }
        }
    }
}
