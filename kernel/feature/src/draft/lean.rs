// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the surface of a wall is while it leans over.
//!
//! A wall turns around its hinge: the line in which it meets the fixed plane, or an edge that stays. Everywhere on the
//! hinge its new normal n keeps a right angle to the hinge and has n · pull = sin(angle). So a flat wall stays flat, a
//! round one around the pull becomes a cone, and any other one becomes the surface that all these planes touch, whose
//! straight lines start at the hinge.

use super::place::{Hold, settle};
use super::{Hinge, SMOOTH, Wall};
use crate::checks::missing;
use geom::{Ends, Frame, Surface, Way};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

/// So many places on a hinge that is no line and no circle. Between them the surface lies within 1e-6 mm of the true one
/// where the hinge bends evenly.
const PLACES: usize = 160;

/// So much further than before a round wall can reach on both sides, in radians. Where that is not enough, its neighbours do
/// not meet it, which ends in an error.
const FURTHER: f64 = 0.4;

/// A face that moves.
#[derive(Clone, Debug)]
pub(super) enum Lean {
    /// Turns around the line through `through` along `along`. The normal at an angle a is
    /// `up` sin a / k + `out` √(1 - (sin a / k)²).
    Flat { through: Vec3, along: Vec3, up: Vec3, out: Vec3, k: f64, from: f64 },
    /// Around the pull, with the radius that it has at the hinge. `turn` is 1 or -1: the sign of its half angle for a
    /// positive angle of the wall.
    Round { frame: Frame, radius: f64, turn: f64, from: f64 },
    /// Any other wall, given by places on its hinge with the normals out of the body.
    Ruled { hinge: Vec<Pivot>, closed: bool, pull: Vec3, heights: [f64; 2], flipped: bool, from: f64 },
    /// A rounding of one radius that touches two other faces. `away` is how far its middle line lies from each of them, on
    /// the side of the normal of their surfaces; `middle` is a place on it.
    Between { beside: [usize; 2], away: [f64; 2], old: Surface, middle: Vec3 },
    /// The ball in a corner, around the place where the middle lines of the roundings beside it meet.
    Ball { beside: Vec<usize>, radius: f64, middle: Vec3, frame: Frame },
}

/// A place on a hinge.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pivot {
    pub at: Vec3,
    /// Along the hinge, with length 1.
    pub along: Vec3,
    /// Out of the body, before the wall leans.
    pub out: Vec3,
}

impl Pivot {
    /// The normal of the leaning wall: at a right angle to the hinge, with this sine towards the pull.
    pub fn leaning(&self, pull: Vec3, sine: f64) -> Result<Vec3> {
        let up = pull - self.along * pull.dot(self.along);
        let k = up.length();
        if sine.abs() >= k * (1.0 - 1e-12) {
            return Err(too_steep());
        }
        let up = up / k;
        let out = self.out - up * self.out.dot(up);
        let Some(out) = out.unit().filter(|_| out.length() > 1e-9) else { return Err(across()) };
        let share = sine / k;
        Ok(up * share + out * (1.0 - share * share).sqrt())
    }
}

fn too_steep() -> Error {
    Error::refused("a wall cannot lean by that angle: its hinge runs too steeply along the pull")
}

fn across() -> Error {
    Error::refused("a face that looks along the pull is no wall: it has no slant")
}

/// The wall for a face that is to lean by `angle`, with the side of the surface that is outside. `mesh` are places of the
/// body, which say how high the walls have to be.
pub(super) fn lean(surface: &Surface, flipped: bool, wall: &Wall, range: [f64; 2], heights: [f64; 2]) -> Result<Lean> {
    let side = if flipped { -1.0 } else { 1.0 };
    let pull = wall.pull;
    let level = |normal: Vec3| normal.cross(pull).length() <= 1e-9;
    match (surface, wall.hinge) {
        (Surface::Plane { frame }, hinge) => {
            let out = frame.z * side;
            let (through, along) = match hinge {
                Hinge::Plane(plane) => {
                    let along = out.cross(plane.z);
                    let Some(along) = along.unit().filter(|_| along.length() > 1e-9) else {
                        return Err(Error::refused("a face that lies along the fixed plane has no hinge"));
                    };
                    let holds =
                        [Hold::On(surface), Hold::Across(plane.origin, plane.z), Hold::Across(frame.origin, along)];
                    let through =
                        settle(&holds, frame.origin).ok_or_else(|| Error::broken("a hinge without a place"))?;
                    (through, along)
                }
                Hinge::Line(through, along) => (through, along),
            };
            let up = pull - along * pull.dot(along);
            let k = up.length();
            let Some(up) = up.unit().filter(|_| k > 1e-9) else { return Err(too_steep()) };
            let across_up = out - up * out.dot(up);
            let Some(leaning_out) = across_up.unit().filter(|_| across_up.length() > 1e-9) else {
                return Err(across());
            };
            let from = out.dot(pull).clamp(-1.0, 1.0).asin();
            Ok(Lean::Flat { through, along, up, out: leaning_out, k, from })
        }
        (_, Hinge::Line(..)) => Err(missing("a round wall that leans around an edge")),
        (Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. }, Hinge::Plane(plane))
            if level(frame.z) && level(plane.z) =>
        {
            let (radius, half) = match surface {
                Surface::Cylinder { radius, .. } => (*radius, 0.0),
                Surface::Cone { radius, half_angle, .. } => (*radius, *half_angle),
                _ => return Err(Error::broken("a round wall that is neither a cylinder nor a cone")),
            };
            let up = if frame.z.dot(pull) > 0.0 { 1.0 } else { -1.0 };
            let height = (plane.origin - frame.origin).dot(frame.z);
            let radius = radius + height * half.tan();
            if radius <= 1e-9 {
                return Err(Error::refused("a cone that ends before it reaches the fixed plane has no hinge"));
            }
            let turn = -side * up;
            let frame = Frame { origin: frame.origin + frame.z * height, ..*frame };
            Ok(Lean::Round { frame, radius, turn, from: turn * half })
        }
        (Surface::Sphere { .. } | Surface::Torus { .. }, _) => {
            Err(Error::refused("a ball or a ring has no straight walls that could lean"))
        }
        (_, Hinge::Plane(plane)) => {
            let closed = (range[1] - range[0] - whole(surface)).abs() < 1e-9 * whole(surface);
            let range = match surface {
                // The wall may have to go on until it meets its neighbours
                Surface::Cylinder { .. } | Surface::Cone { .. } if !closed => {
                    let more = FURTHER.min((TAU - (range[1] - range[0])) * 0.4);
                    [range[0] - more, range[1] + more]
                }
                _ => range,
            };
            let hinge = hinge(surface, side, plane, range)?;
            let sines: Vec<f64> = hinge.iter().map(|pivot| pivot.out.dot(pull)).collect();
            let (least, most) = sines.iter().fold((1.0f64, -1.0f64), |(a, b), s| (a.min(*s), b.max(*s)));
            let from = if most - least < 1e-9 { least.clamp(-1.0, 1.0).asin() } else { 0.0 };
            Ok(Lean::Ruled { hinge, closed, pull, heights, flipped, from })
        }
    }
}

/// How far u goes until a surface is around; without an end for one that is open.
fn whole(surface: &Surface) -> f64 {
    match surface {
        Surface::Spline(spline) if spline.is_closed_u() => spline.domain_u().1 - spline.domain_u().0,
        Surface::Spline(_) => f64::MAX,
        _ => TAU,
    }
}

/// Places at equal steps of u on the line in which a wall with straight lines along v meets a plane.
fn hinge(surface: &Surface, side: f64, plane: &Frame, range: [f64; 2]) -> Result<Vec<Pivot>> {
    if let Surface::Spline(spline) = surface
        && spline.degree_v != 1
    {
        return Err(missing("a slant for a face that bends in both directions"));
    }
    let mut result = Vec::with_capacity(PLACES + 1);
    for i in 0..=PLACES {
        let u = range[0] + (range[1] - range[0]) * i as f64 / PLACES as f64;
        let line = |v: f64| {
            let at = surface.derivatives(u, v);
            (at.point, at.v)
        };
        let mut v = 0.0;
        for _ in 0..4 {
            let (p, way) = line(v);
            let rise = way.dot(plane.z);
            if rise.abs() < 1e-9 * way.length() {
                return Err(Error::refused(
                    "the straight lines of a wall run along the fixed plane, so it has no hinge",
                ));
            }
            // A spline ends; its first straight line goes on in the same direction
            let next = v - (p - plane.origin).dot(plane.z) / rise;
            if let Surface::Spline(spline) = surface {
                let (low, high) = spline.domain_v();
                if next < low - 1e-9 * (high - low) || next > high + 1e-9 * (high - low) {
                    return Err(missing("a slant around a plane that does not cut a wall of any shape"));
                }
                v = next.clamp(low, high);
            } else {
                v = next;
            }
        }
        let normal = surface.normal(u, v).ok_or_else(|| Error::refused("a wall has a place without a normal"))?;
        let out = normal * side;
        let along = out.cross(plane.z);
        let along = along.unit().filter(|_| along.length() > 1e-9);
        let along = along.ok_or_else(|| Error::refused("a wall that lies along the fixed plane has no hinge"))?;
        result.push(Pivot { at: line(v).0, along, out });
    }
    Ok(result)
}

impl Lean {
    /// The angle between the wall and the pull before it leans; none for a rounding, which only follows.
    pub fn from(&self) -> Option<f64> {
        match self {
            Lean::Flat { from, .. } | Lean::Round { from, .. } | Lean::Ruled { from, .. } => Some(*from),
            Lean::Between { .. } | Lean::Ball { .. } => None,
        }
    }

    /// The surface once the wall leans by `angle`. `flipped` faces keep their side.
    pub fn at(&self, angle: f64, flipped: bool) -> Result<Surface> {
        match self {
            Lean::Flat { through, along, up, out, k, .. } => {
                let share = angle.sin() / k;
                if share.abs() >= 1.0 - 1e-12 {
                    return Err(too_steep());
                }
                let normal = *up * share + *out * (1.0 - share * share).sqrt();
                let normal = if flipped { -normal } else { normal };
                let frame =
                    Frame::new(*through, normal, *along).ok_or_else(|| Error::broken("a wall without a frame"))?;
                Ok(Surface::Plane { frame })
            }
            Lean::Round { frame, radius, turn, .. } => {
                let half_angle = turn * angle;
                if half_angle.abs() >= FRAC_PI_2 - 1e-9 {
                    return Err(too_steep());
                }
                Ok(if half_angle.abs() < 1e-12 {
                    Surface::Cylinder { frame: *frame, radius: *radius }
                } else {
                    Surface::Cone { frame: *frame, radius: *radius, half_angle }
                })
            }
            Lean::Ruled { hinge, closed, pull, heights, flipped, .. } => {
                ruled(hinge, *closed, *pull, *heights, *flipped, angle)
            }
            _ => Err(Error::broken("a rounding leans only together with the faces beside it")),
        }
    }
}

/// The straight line of a leaning wall that starts at a place of its hinge, for a rise of 1 mm along the pull.
///
/// It is the steepest line of the plane that touches the wall there: n · pull is the same everywhere, so n changes across
/// the pull and across n, and beside each other the planes cross in a line at a right angle to that change.
pub(super) fn ruling(pivot: &Pivot, pull: Vec3, angle: f64) -> Result<Vec3> {
    let normal = pivot.leaning(pull, angle.sin())?;
    let way = pull - normal * normal.dot(pull);
    let rise = way.dot(pull);
    if rise < 1e-9 { Err(too_steep()) } else { Ok(way / rise) }
}

fn ruled(hinge: &[Pivot], closed: bool, pull: Vec3, heights: [f64; 2], flipped: bool, angle: f64) -> Result<Surface> {
    let ways = hinge.iter().map(|pivot| ruling(pivot, pull, angle)).collect::<Result<Vec<Vec3>>>()?;
    let count = if closed { hinge.len() - 1 } else { hinge.len() };
    let mut points = Vec::with_capacity(2 * count);
    for (pivot, way) in hinge.iter().zip(&ways).take(count) {
        for height in heights {
            points.push(pivot.at + *way * (height - pivot.at.dot(pull)));
        }
    }
    // Neighbouring straight lines must not cross between the lowest and the highest place of the body
    for i in 0..count - usize::from(!closed) {
        let next = (i + 1) % count;
        let steps = [0, 1].map(|end| points[2 * next + end] - points[2 * i + end]);
        if steps.iter().any(|step| step.dot(hinge[next].at - hinge[i].at) <= 0.0) {
            return Err(missing("a wall that leans so far that it crosses itself"));
        }
    }
    let u = Way::even(count, 0.0, 1.0, if closed { Ends::Ring } else { Ends::Open });
    let v = Way::even(2, 0.0, 1.0, Ends::Open);
    let surface = geom::SplineSurface::through_grid(&points, &u, &v).map_err(Error::broken)?;
    // The normal has to stay on the side where it was
    let looks = surface.normal(0.5 / count as f64, 0.5).map_or(0.0, |normal| normal.dot(hinge[0].out));
    let surface = if (looks < 0.0) != flipped { surface.reversed_u() } else { surface };
    Ok(Surface::Spline(Arc::new(surface)))
}

/// Whether two directions are the same within the angle at which faces pass smoothly into each other.
pub(super) fn smooth(a: Vec3, b: Vec3) -> bool {
    a.cross(b).length() <= SMOOTH && a.dot(b) > 0.0
}
