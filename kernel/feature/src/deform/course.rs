// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bend, twist, taper and stretch: changes that depend on the height along one axis.
//!
//! All four send each cross-section, the points at one height, to its new place without bending it (Barr, "Global and
//! local deformations of solid primitives", 1984). Between two heights the change happens; below them the body stays
//! where it is, and above them it goes along as the last cross-section does.

use super::image::{Deformed, ON, Rule, deformed};
use crate::checks::finite;
use body::measure::Patch;
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment, Surface, patches};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Heights closer together than this, in millimetres, are one.
const LEVEL: f64 = 1e-8;
/// Directions this near to each other are the same, as the sine of the angle between them.
const SAME_WAY: f64 = 1e-12;

/// The part of a body in which it changes. z of the frame is the axis along which the heights count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Between {
    /// A point of the axis and its direction. What x means is said where a function takes this.
    pub frame: Frame,
    /// The height from which on the body changes, in millimetres along z. Everything below stays where it is.
    pub from: f64,
    /// The height at which the change ends, above `from`. Everything beyond moves as a rigid piece.
    pub to: f64,
}

/// What happens between the two heights.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// The radius of the middle line.
    Bend { radius: f64 },
    /// Radians for each millimetre.
    Twist { rate: f64 },
    /// By how much the factors along x and y grow with each millimetre.
    Taper { rates: [f64; 2] },
    /// The factor along z.
    Longer { factor: f64 },
}

pub(super) struct Course {
    part: Between,
    kind: Kind,
    /// The rule between the heights holds everywhere.
    endless: bool,
}

/// The body bent around an axis, by an angle in radians above 0, between two heights. The line through the origin of the
/// frame along z keeps its length and becomes an arc, which bends towards x: its centre lies `(to - from) / angle`
/// along x from the place at `from`, and the axis of the bend runs along y. What lies nearer to that axis than the line is
/// pressed together, what lies farther away is stretched, and cross-sections stay as they are.
///
/// Planes along and across the axis become cylinders, cones and planes, rods along z become rings; all other bent faces and
/// edges are splines at most `within` millimetres (from 1e-7 to 0.01) beside the exact shape.
///
/// Refused: a body that reaches the axis of the bend between the two heights, and one that runs into itself.
pub fn bend(shapes: &mut Shapes, body: &Body, part: &Between, angle: f64, within: f64) -> Result<Deformed> {
    let length = part.check()?;
    if !(angle > 0.0 && angle.is_finite()) {
        return Err(Error::refused(format!("a bend by {angle} radians: turn the frame to bend to the other side")));
    }
    let course = Course::new(part, Kind::Bend { radius: length / angle });
    let result = deformed(shapes, body, &course, within)?;
    super::apart(shapes, &result.body, "the bend")?;
    Ok(result)
}

/// The body twisted around the z axis of the frame: the cross-section at `to` is turned by `angle` radians, right-handed,
/// and those between the two heights evenly less. The volume stays the same.
///
/// Faces that are round around the axis or square to it stay what they are; the others are splines at most `within`
/// millimetres (from 1e-7 to 0.01) beside the exact shape.
pub fn twist(shapes: &mut Shapes, body: &Body, part: &Between, angle: f64, within: f64) -> Result<Deformed> {
    let length = part.check()?;
    if !angle.is_finite() {
        return Err(Error::refused("a twist by an angle that is not a number"));
    }
    if angle == 0.0 {
        return Ok(Deformed { body: body.clone(), gap: 0.0 });
    }
    deformed(shapes, body, &Course::new(part, Kind::Twist { rate: angle / length }), within)
}

/// The body made narrower or wider along the axis: the cross-section at `to` is scaled by the two factors along x and y
/// of the frame, both above 0, around the axis, and those between the heights evenly less.
///
/// Planes and round walls along the axis stay exact: planes, cones, or splines with weights. Other faces are splines at
/// most `within` millimetres (from 1e-7 to 0.01) beside the exact shape.
pub fn taper(shapes: &mut Shapes, body: &Body, part: &Between, factors: [f64; 2], within: f64) -> Result<Deformed> {
    let length = part.check()?;
    if !factors.iter().all(|factor| *factor > 0.0 && factor.is_finite()) {
        return Err(Error::refused(format!("a taper by {factors:?}: the factors have to be above 0")));
    }
    let rates = factors.map(|factor| (factor - 1.0) / length);
    deformed(shapes, body, &Course::new(part, Kind::Taper { rates }), within)
}

/// The body with the part between the two heights made `factor` times as long, above 0; what lies beyond moves along. All
/// faces stay exact.
pub fn stretch(shapes: &mut Shapes, body: &Body, part: &Between, factor: f64) -> Result<Body> {
    part.check()?;
    if !(factor > 0.0 && factor.is_finite()) {
        return Err(Error::refused(format!("a part cannot be made {factor} times as long")));
    }
    let course = Course::new(part, Kind::Longer { factor });
    Ok(deformed(shapes, body, &course, 1e-6)?.body)
}

impl Between {
    /// Its length, if frame and heights are sound.
    fn check(&self) -> Result<f64> {
        let Frame { origin, x, y, z } = self.frame;
        let square = [x.dot(y), y.dot(z), z.dot(x), x.length() - 1.0, y.length() - 1.0, z.length() - 1.0];
        let sound = finite(origin) && square.iter().all(|off| off.abs() < 1e-9) && x.cross(y).dot(z) > 0.0;
        let length = self.to - self.from;
        if !sound || !length.is_finite() || length < ON {
            return Err(Error::refused("a change along an axis needs a right-handed frame and two heights that rise"));
        }
        Ok(length)
    }
}

impl Course {
    fn new(part: &Between, kind: Kind) -> Course {
        Course { part: *part, kind, endless: false }
    }

    /// Everything bent around an axis: the plane x = 0 of the frame is rolled up to the cylinder with this radius that
    /// touches it along y.
    pub(super) fn rolled(frame: Frame, radius: f64) -> Course {
        Course { part: Between { frame, from: 0.0, to: 1.0 }, kind: Kind::Bend { radius }, endless: true }
    }

    /// Where a point goes by the rule between the two heights, in the frame.
    fn put(&self, p: Vec3) -> Vec3 {
        self.section(p.z).point(p)
    }

    /// The matrix, in the frame, that does to the cross-section at a height what the rule does.
    fn section(&self, z: f64) -> Matrix {
        let from = self.part.from;
        let up = z - from;
        match self.kind {
            Kind::Bend { radius } => {
                let (sin, cos) = (up / radius).sin_cos();
                let (x, along) = (Vec3::new(cos, 0.0, -sin), Vec3::new(sin, 0.0, cos));
                // The point of the middle line, without the digits that 1 - cos would lose
                let half = (0.5 * up / radius).sin();
                let middle = Vec3::new(2.0 * radius * half * half, 0.0, from + radius * sin);
                Matrix { x, y: Vec3::Y, z: along, origin: middle - along * z }
            }
            Kind::Twist { rate } => {
                let (sin, cos) = (up * rate).sin_cos();
                Matrix { x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z, origin: Vec3::ZERO }
            }
            Kind::Taper { rates: [a, b] } => {
                Matrix { x: Vec3::X * (1.0 + a * up), y: Vec3::Y * (1.0 + b * up), ..Matrix::IDENTITY }
            }
            Kind::Longer { factor } => {
                Matrix { z: Vec3::Z * factor, origin: Vec3::Z * (from * (1.0 - factor)), ..Matrix::IDENTITY }
            }
        }
    }

    /// The rule beyond the upper height, in the frame.
    fn beyond(&self) -> Matrix {
        let Between { from, to, .. } = self.part;
        match self.kind {
            Kind::Longer { factor } => Matrix { origin: Vec3::Z * ((to - from) * (factor - 1.0)), ..Matrix::IDENTITY },
            _ => self.section(to),
        }
    }

    /// A matrix that works in the frame, for points of space.
    fn outside(&self, inner: &Matrix) -> Matrix {
        if *inner == Matrix::IDENTITY {
            return *inner;
        }
        let frame = &self.part.frame;
        let back = |v: Vec3| frame.vector(inner.vector(Vec3::new(v.dot(frame.x), v.dot(frame.y), v.dot(frame.z))));
        let (x, y, z) = (back(Vec3::X), back(Vec3::Y), back(Vec3::Z));
        let still = Matrix { x, y, z, origin: Vec3::ZERO }.vector(frame.origin);
        Matrix { x, y, z, origin: frame.point(inner.origin) - still }
    }

    fn point_at(&self, p: Vec3, z: f64) -> Vec3 {
        let Between { from, to, frame } = &self.part;
        if self.endless {
            frame.point(self.put(frame.local(p)))
        } else if z <= *from {
            p
        } else if z >= *to {
            frame.point(self.beyond().point(frame.local(p)))
        } else {
            frame.point(self.put(frame.local(p)))
        }
    }

    /// A direction in the frame.
    fn way(&self, v: Vec3) -> Vec3 {
        let frame = &self.part.frame;
        Vec3::new(v.dot(frame.x), v.dot(frame.y), v.dot(frame.z))
    }

    /// A surface or curve given in the frame, in space.
    fn placed(&self, frame: Frame) -> Frame {
        let own = &self.part.frame;
        Frame {
            origin: own.point(frame.origin),
            x: own.vector(frame.x),
            y: own.vector(frame.y),
            z: own.vector(frame.z),
        }
    }

    fn bent(&self, patch: &Patch, on: Vec3, radius: f64) -> Result<Option<(Surface, bool)>> {
        let own = &self.part.frame;
        // The axis of the bend, with angles from the direction in which the middle line begins
        let axis =
            |y: f64| Frame { origin: Vec3::new(radius, y, self.part.from), x: -Vec3::X, y: -Vec3::Z, z: -Vec3::Y };
        Ok(match patch.surface() {
            Surface::Plane { frame } => {
                let (n, at) = (self.way(frame.z), own.local(on));
                if n.z.abs() > SAME_WAY {
                    return Ok(None);
                }
                if n.x.abs() <= SAME_WAY {
                    return Ok(Some((patch.surface().clone(), false)));
                }
                if n.y.abs() <= SAME_WAY {
                    let radius = radius - at.x;
                    let wall = Surface::Cylinder { frame: self.placed(axis(0.0)), radius };
                    return Ok(Some((wall, n.x > 0.0)));
                }
                // A line that leans against the axis turns into a cone, whose radius is measured beside `at`
                let half_angle = (n.y / n.x).atan();
                let frame = axis(at.y);
                let wall = Surface::Cone { frame: self.placed(frame), radius: radius - at.x, half_angle: -half_angle };
                Some((wall, n.x > 0.0))
            }
            Surface::Cylinder { frame, radius: minor } if self.way(frame.z).cross(Vec3::Z).length() <= SAME_WAY => {
                let at = own.local(frame.origin);
                let major = radius - at.x;
                (major > *minor)
                    .then(|| (Surface::Torus { frame: self.placed(axis(at.y)), major, minor: *minor }, false))
            }
            _ => None,
        })
    }

    /// Whether a surface of revolution turns around the axis.
    fn is_around(&self, surface: &Surface) -> bool {
        let own = &self.part.frame;
        let on_axis = |frame: &Frame| {
            let at = own.local(frame.origin);
            at.x.hypot(at.y) <= LEVEL
        };
        let turns = |frame: &Frame| on_axis(frame) && self.way(frame.z).cross(Vec3::Z).length() <= SAME_WAY;
        match surface {
            Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } | Surface::Torus { frame, .. } => {
                turns(frame)
            }
            Surface::Sphere { frame, .. } => on_axis(frame),
            Surface::Plane { .. } | Surface::Spline(_) => false,
        }
    }

    fn tapered(&self, patch: &Patch, [a, b]: [f64; 2]) -> Result<Option<(Surface, bool)>> {
        let own = &self.part.frame;
        let from = self.part.from;
        match patch.surface() {
            Surface::Plane { frame } => {
                let (n, at) = (self.way(frame.z), own.local(frame.origin));
                // n x = d becomes n x = d s(z), as long as both factors that take part are the same
                let rate = if a == b || n.y.abs() <= SAME_WAY {
                    a
                } else if n.x.abs() <= SAME_WAY {
                    b
                } else {
                    return self.straight(patch);
                };
                if n.z.abs() > SAME_WAY {
                    return Ok(None);
                }
                let d = n.x * at.x + n.y * at.y;
                let normal = Vec3::new(n.x, n.y, -d * rate);
                let origin = Vec3::new(n.x * d, n.y * d, from);
                let plane = Frame::new(origin, normal, Vec3::new(-n.y, n.x, 0.0));
                let plane = plane.ok_or_else(|| Error::broken("a plane without a direction"))?;
                Ok(Some((Surface::Plane { frame: self.placed(plane) }, false)))
            }
            Surface::Cylinder { radius, .. } if a == b && self.is_around(patch.surface()) => {
                let frame = self.placed(Frame { origin: Vec3::Z * from, ..Frame::WORLD });
                Ok(Some((Surface::Cone { frame, radius: *radius, half_angle: (radius * a).atan() }, false)))
            }
            Surface::Cylinder { .. } => self.straight(patch),
            _ => Ok(None),
        }
    }

    /// A plane or a cylinder along the axis: its lines along it stay lines under a taper, so a spline of degree 1 in that
    /// direction is exact.
    fn straight(&self, patch: &Patch) -> Result<Option<(Surface, bool)>> {
        let (surface, [mut u, mut v]) = (patch.surface(), patch.range()?);
        let along = match surface {
            Surface::Plane { frame } => Frame::new(frame.origin, frame.z, self.part.frame.z),
            Surface::Cylinder { frame, .. } => Some(*frame),
            _ => None,
        };
        let Some(along) = along else { return Ok(None) };
        let flat = matches!(surface, Surface::Plane { .. });
        let up = self.way(if flat { along.x } else { along.z });
        if up.cross(Vec3::Z).length() > SAME_WAY {
            return Ok(None);
        }
        let surface = match surface {
            Surface::Plane { frame } => {
                // The range in the turned frame, from the corners of the one in the old frame
                let ends = [(u.0, v.0), (u.0, v.1), (u.1, v.0), (u.1, v.1)];
                let ends = ends.map(|(a, b)| along.local(frame.point(Vec3::new(a, b, 0.0))));
                let least = |f: fn(&Vec3) -> f64| ends.iter().map(f).fold(f64::MAX, f64::min);
                let most = |f: fn(&Vec3) -> f64| ends.iter().map(f).fold(f64::MIN, f64::max);
                (u, v) = ((least(|p| p.x), most(|p| p.x)), (least(|p| p.y), most(|p| p.y)));
                Surface::Plane { frame: along }
            }
            other => {
                u.1 = u.1.min(u.0 + TAU);
                other.clone()
            }
        };
        let mut spline = patches::as_spline(&surface, u, v)?;
        if if flat { spline.degree_u } else { spline.degree_v } != 1 {
            return Err(Error::broken("a straight wall is not straight as a spline"));
        }
        for p in &mut spline.points {
            *p = self.part.frame.point(self.put(self.part.frame.local(*p)));
        }
        Ok(Some((Surface::Spline(Arc::new(spline)), false)))
    }
}

impl Rule for Course {
    fn point(&self, p: Vec3) -> Result<Vec3> {
        Ok(self.point_at(p, self.part.frame.local(p).z))
    }

    fn growth(&self, p: Vec3) -> Result<f64> {
        let local = self.part.frame.local(p);
        if let (Kind::Bend { radius }, true) = (self.kind, self.endless) {
            return Ok(1.0 - local.x / radius);
        }
        let up = local.z.clamp(self.part.from, self.part.to) - self.part.from;
        let inside = local.z > self.part.from + ON && local.z < self.part.to - ON;
        Ok(match self.kind {
            // A body that does not reach the bend may lie beyond its axis
            Kind::Bend { radius } if local.z >= self.part.from - ON && local.z <= self.part.to + ON => {
                1.0 - local.x / radius
            }
            Kind::Bend { .. } | Kind::Twist { .. } => 1.0,
            Kind::Taper { rates: [a, b] } => (1.0 + a * up) * (1.0 + b * up),
            Kind::Longer { factor } => {
                if inside {
                    factor
                } else {
                    1.0
                }
            }
        })
    }

    fn borders(&self) -> Vec<Frame> {
        let Between { frame, from, to } = self.part;
        if self.endless {
            return Vec::new();
        }
        [from, to].map(|height| Frame { origin: frame.origin + frame.z * height, ..frame }).to_vec()
    }

    fn matrix(&self, places: &[Vec3]) -> Option<Matrix> {
        let heights = places.iter().map(|p| self.part.frame.local(*p).z);
        let (low, high) = heights.fold((f64::MAX, f64::MIN), |(low, high), z| (low.min(z), high.max(z)));
        let inner = if !self.endless && high <= self.part.from + ON {
            Matrix::IDENTITY
        } else if !self.endless && low >= self.part.to - ON {
            self.beyond()
        } else if high - low <= LEVEL || matches!(self.kind, Kind::Longer { .. }) {
            self.section(0.5 * (low + high))
        } else {
            return None;
        };
        Some(self.outside(&inner))
    }

    fn smooth(&self, p: Vec3) -> Result<Vec3> {
        let frame = &self.part.frame;
        Ok(frame.point(self.put(frame.local(p))))
    }

    fn curve(&self, edge: &Segment) -> Option<Segment> {
        let Curve::Line { .. } = edge.curve else { return None };
        let frame = &self.part.frame;
        let (a, b) = (frame.local(edge.start_point()), frame.local(edge.end_point()));
        if (a.x - b.x).hypot(a.y - b.y) > LEVEL {
            return None;
        }
        match self.kind {
            Kind::Bend { radius } => {
                let around =
                    Frame { origin: Vec3::new(radius, a.y, self.part.from), x: -Vec3::X, y: Vec3::Z, z: Vec3::Y };
                let [start, end] = [a, b].map(|p| (p.z - self.part.from) / radius);
                let radius = radius - a.x;
                Some(Segment { curve: Curve::Circle { frame: self.placed(around), radius }, start, end })
            }
            Kind::Taper { .. } => {
                let (from, to) = (frame.point(self.put(a)), frame.point(self.put(b)));
                let direction = (to - from).unit()?;
                Some(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() })
            }
            Kind::Twist { .. } if a.x.hypot(a.y) <= LEVEL => Some(edge.clone()),
            _ => None,
        }
    }

    fn surface(&self, patch: &Patch, corners: &[Vec3]) -> Result<Option<(Surface, bool)>> {
        match self.kind {
            Kind::Bend { radius } => self.bent(patch, corners[0], radius),
            Kind::Twist { .. } => Ok(self.is_around(patch.surface()).then(|| (patch.surface().clone(), false))),
            Kind::Taper { rates } => self.tapered(patch, rates),
            Kind::Longer { .. } => Ok(None),
        }
    }

    fn along(&self) -> Option<Vec3> {
        Some(self.part.frame.z)
    }
}
