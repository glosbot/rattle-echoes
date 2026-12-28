// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Joints and the poses they allow.
//!
//! Not measured in Fusion, so chosen here: that faces touch when `flipped` is false, the x axes of the frames on faces
//! and edges, the order in which a ball turns, and which part stays when none is grounded.

mod pose;

pub use pose::poses;

use crate::construction::SAME;
use crate::inverse;
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};

/// How the second of two occurrences may move against the first. The frames of an ordinary joint are brought together
/// first; an as-built joint leaves both where they are.
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    /// The two occurrences, by the numbers that the caller of `poses` gives them.
    pub parts: [u32; 2],
    /// Where the second part stands against the first when every motion is at 0.
    pub rest: Matrix,
    /// What may move, one after the other: nothing in a rigid joint, one turn in a hinge, one slide in a slider, a turn
    /// and a slide in a cylindrical joint, three turns in a ball. Each one carries the lines of those after it along.
    pub motions: Vec<Motion>,
}

/// One free movement of a joint and its present value. Values are radians for a turn and millimetres for a slide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Whether `value` is an angle or a length.
    pub kind: MotionKind,
    /// A point on the line it turns around or slides along, in the coordinates of the first part, when all motions are
    /// at 0.
    pub origin: Vec3,
    /// The direction of this line. A positive turn is right-handed around it, a positive slide goes along it.
    pub direction: Vec3,
    /// How far it has moved from the place at rest.
    pub value: f64,
    /// The lowest value allowed, if there is one.
    pub low: Option<f64>,
    /// The highest value allowed, if there is one.
    pub high: Option<f64>,
    /// The value it goes back to when nobody drives it.
    pub home: Option<f64>,
}

/// The two ways to move; every joint is made of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionKind {
    /// Around the line.
    Turn,
    /// Along the line.
    Slide,
}

impl Joint {
    /// Both parts stay where they are now, and all motions begin there.
    pub fn as_built(parts: [u32; 2], places: [Matrix; 2], motions: Vec<Motion>) -> Result<Joint> {
        places.iter().try_for_each(pose::check_rigid)?;
        Ok(Joint { parts, rest: places[1].then(&inverse(&places[0])?), motions })
    }

    /// Brings a frame of the second part to a frame of the first, each in the coordinates of its own part. Their z axes
    /// then point at each other, so that two faces touch, or the same way if `flipped`. The second frame is `offset`
    /// along the first one's z axis and its x axis is turned by `angle` around it.
    pub fn between(
        parts: [u32; 2],
        frames: [Frame; 2],
        flipped: bool,
        angle: f64,
        offset: f64,
        motions: Vec<Motion>,
    ) -> Result<Joint> {
        let [to, from] = &frames;
        let x = to.x * angle.cos() + to.y * angle.sin();
        let z = if flipped { to.z } else { -to.z };
        let target = Frame::new(to.origin + to.z * offset, z, x).filter(|_| offset.is_finite()).ok_or_else(|| {
            Error::refused(format!("a joint cannot be turned by {angle} rad and moved by {offset} mm"))
        })?;
        let carried = |v: Vec3| target.vector(Vec3::new(v.dot(from.x), v.dot(from.y), v.dot(from.z)));
        let origin = target.origin - carried(from.origin);
        let rest = Matrix { x: carried(Vec3::X), y: carried(Vec3::Y), z: carried(Vec3::Z), origin };
        Ok(Joint { parts, rest, motions })
    }

    /// The frame of a joint on a face. z is the outward normal of a flat or a spline face with `key` on it, and the
    /// axis of a round one with `key` on this axis. `reversed` as in `body::Face`.
    pub fn on_face(face: &Surface, reversed: bool, key: Vec3) -> Result<Frame> {
        let (frame, fits) = match face {
            Surface::Plane { frame } => (*frame, frame.local(key).z.abs() < SAME),
            Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } | Surface::Torus { frame, .. } => {
                let local = frame.local(key);
                return on(Frame { origin: key, ..*frame }, local.x.hypot(local.y) < SAME);
            }
            Surface::Sphere { frame, .. } => return on(*frame, (key - frame.origin).length() < SAME),
            Surface::Spline(_) => {
                let foot = face.nearest(key);
                let frame = face.normal(foot.u, foot.v).and_then(|normal| Frame::around(key, normal));
                let frame = frame.ok_or_else(|| Error::refused("the face has no normal at the point of the joint"))?;
                (frame, foot.distance.abs() < SAME)
            }
        };
        let outward = if reversed { Frame { y: -frame.y, z: -frame.z, ..frame } } else { frame };
        on(Frame { origin: key, ..outward }, fits)
    }

    /// The frame of a joint on an edge. z runs along a line or a spline with `key` on it. For a circle or an ellipse it
    /// is the axis, and `key` is the centre or a point on the curve. A single point needs no function: its frame has the
    /// axes of the part.
    pub fn on_edge(edge: &Segment, key: Vec3) -> Result<Frame> {
        let t = edge.nearest(key);
        let on_curve = (edge.curve.point(t) - key).length() < SAME;
        match &edge.curve {
            Curve::Circle { frame, .. } | Curve::Ellipse { frame, .. } => {
                on(Frame { origin: key, ..*frame }, on_curve || (key - frame.origin).length() < SAME)
            }
            Curve::Line { .. } | Curve::Spline(_) => {
                let forwards = if edge.start <= edge.end { 1.0 } else { -1.0 };
                let frame = Frame::around(key, edge.curve.derivatives(t)[1] * forwards);
                on(
                    frame.ok_or_else(|| Error::refused("the edge has no direction at the point of the joint"))?,
                    on_curve,
                )
            }
        }
    }

    /// The joint as it is when nobody drives it.
    pub fn at_home(&self) -> Joint {
        let motions = self.motions.iter().map(|m| Motion { value: m.home.unwrap_or(m.value), ..*m }).collect();
        Joint { motions, ..self.clone() }
    }
}

fn on(frame: Frame, fits: bool) -> Result<Frame> {
    if fits { Ok(frame) } else { Err(Error::refused("the point of the joint does not belong to its face or edge")) }
}

/// The motions of every kind of joint, at 0 and without limits. A rigid joint has none. `place` is the frame of the
/// joint; it and the directions are in the coordinates of the first part.
impl Motion {
    fn new(kind: MotionKind, place: &Frame, direction: Vec3) -> Result<Motion> {
        let direction = direction.unit().ok_or_else(|| Error::refused("a joint needs a direction to move in"))?;
        Ok(Motion { kind, origin: place.origin, direction, value: 0.0, low: None, high: None, home: None })
    }

    /// A hinge.
    pub fn revolute(place: &Frame, axis: Vec3) -> Result<Vec<Motion>> {
        Ok(vec![Motion::new(MotionKind::Turn, place, axis)?])
    }

    /// Slides along a line without turning.
    pub fn slider(place: &Frame, direction: Vec3) -> Result<Vec<Motion>> {
        Ok(vec![Motion::new(MotionKind::Slide, place, direction)?])
    }

    /// Turns around a line and slides along it.
    pub fn cylindrical(place: &Frame, axis: Vec3) -> Result<Vec<Motion>> {
        Ok(vec![Motion::new(MotionKind::Turn, place, axis)?, Motion::new(MotionKind::Slide, place, axis)?])
    }

    /// Slides along a slot of the first part and turns around the pin, wherever that is in the slot.
    pub fn pin_slot(place: &Frame, axis: Vec3, slot: Vec3) -> Result<Vec<Motion>> {
        Ok(vec![Motion::new(MotionKind::Slide, place, slot)?, Motion::new(MotionKind::Turn, place, axis)?])
    }

    /// Slides along `first` and at a right angle to it, both in the plane, and turns around the plane's normal.
    pub fn planar(place: &Frame, normal: Vec3, first: Vec3) -> Result<Vec<Motion>> {
        let turn = Motion::new(MotionKind::Turn, place, normal)?;
        let slide = Motion::new(MotionKind::Slide, place, first)?;
        square(turn, slide)?;
        let across = Motion { direction: turn.direction.cross(slide.direction), ..slide };
        Ok(vec![slide, across, turn])
    }

    /// Turns around `pitch`, then around the `yaw` axis that this took along, then around the third axis, pitch × yaw,
    /// that both took along.
    pub fn ball(place: &Frame, pitch: Vec3, yaw: Vec3) -> Result<Vec<Motion>> {
        let pitch = Motion::new(MotionKind::Turn, place, pitch)?;
        let yaw = Motion::new(MotionKind::Turn, place, yaw)?;
        square(pitch, yaw)?;
        Ok(vec![pitch, yaw, Motion { direction: pitch.direction.cross(yaw.direction), ..yaw }])
    }
}

fn square(a: Motion, b: Motion) -> Result<()> {
    // Rounding in the directions that a caller worked out, in radians.
    const SQUARE: f64 = 1e-9;
    if a.direction.dot(b.direction).abs() > SQUARE {
        return Err(Error::refused("the two directions of a joint must stand at a right angle to each other"));
    }
    Ok(())
}
