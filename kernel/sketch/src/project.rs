// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points, curves, edges, faces and bodies as curves of a sketch: straight onto its plane or along any light, cut by the
//! plane, or as they lie in space.
//!
//! [`Look::throw`] says where a curve falls. This module adds what a sketch needs beside it: every place comes once
//! (`once`), what is seen from its side is one line and from its end one point, and a spline that is a circle becomes
//! one. `faces` puts edges and the curves together on which a round face turns away, `outline` looks for the border of the
//! shadow, `cut` for what the plane goes through, `space` leaves everything where it is, and `draw` writes the result into
//! a [`Drawing`](crate::Drawing) and lets it follow.

mod cut;
mod draw;
mod faces;
mod fold;
mod once;
mod outline;
mod round;
mod space;
mod within;

pub use cut::{cut_body, cut_curves, cut_edges, cut_faces, cut_plane};
pub use draw::Drawn;
pub use faces::{Lines, project_body, project_edges, project_faces};
pub use outline::{project_outline, project_outline_of_faces};
pub use space::{include, include_body, include_edges, include_faces};

use crate::plane::{TOUCH, given};
use body::{Body, Look, Shapes, Topology};
use fold::unfolded;
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use once::{once, points_once};
use round::as_circle;
use std::f64::consts::TAU;

/// Below this sine a direction runs along another one: 1e-7 mm on 100 mm. As in `body`.
const ALONG: f64 = 1e-9;
/// A point this close to the plane through the eye is not before it, in millimetres. As in `body`.
const FLAT: f64 = 1e-6;

/// What an edge leaves on a sketch plane.
#[derive(Clone, Debug, PartialEq)]
pub enum Shadow {
    /// A curve in the plane of the sketch, in its coordinates.
    Curve(Segment),
    /// The edge runs straight towards the plane.
    Point(Vec3),
}

/// A body with its table of surfaces, its faces and its edges.
#[derive(Clone, Copy, Debug)]
pub struct Model<'a> {
    /// The table that the body belongs to.
    pub shapes: &'a Shapes,
    /// The body: a solid or a surface body.
    pub body: &'a Body,
    /// What [`body::topology`] gives for it.
    pub topology: &'a Topology,
}

/// Where a curve of a sketch comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    /// A curve of the list that was given, by its place there.
    Curve(u32),
    /// An edge, as a number in [`Topology::edges`].
    Edge(u32),
    /// A face, as a number in [`Topology::faces`]: a curve on which it turns away, or in which the plane cuts it.
    Face(u32),
    /// A corner, as a number in [`Topology::corners`].
    Corner(u32),
    /// A surface, as a number in [`Shapes::surfaces`]: an outline of solids knows only that.
    Surface(u32),
}

/// A curve or a point that was taken over, in the coordinates of the sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece<T> {
    /// The curve or the point itself.
    pub shape: T,
    /// Everything that lies at this place, in rising order.
    pub of: Vec<Part>,
}

/// Curves and points for a sketch, in its coordinates. No two of the curves lie on each other. A point at the end of a
/// curve is not listed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    /// The curves, in the order of the edges and faces that they come from.
    pub curves: Vec<Piece<Segment>>,
    /// The points: what is seen from its end, and what the plane only touches.
    pub points: Vec<Piece<Vec3>>,
}

impl Taken {
    /// This and another one together. What lies on something that is here already comes once.
    pub fn with(self, other: Taken) -> Taken {
        let curves = once(self.curves.into_iter().chain(other.curves).collect());
        let points = self.points.into_iter().chain(other.points).collect();
        Taken { points: points_once(points, &curves), curves }
    }

    /// Whether nothing was found.
    pub fn is_empty(&self) -> bool {
        self.curves.is_empty() && self.points.is_empty()
    }

    fn new(curves: Vec<Piece<Segment>>, points: Vec<Piece<Vec3>>) -> Taken {
        Taken { curves, points }.with(Taken::default())
    }
}

/// The look straight onto the plane of a sketch, against the z axis of `place`.
pub fn straight(place: &Frame) -> Look {
    Look::Along(-place.z)
}

/// Projects an edge onto the plane of a sketch, straight along the z axis of `place`. The edge is in the coordinates
/// that `place` is given in, the result in those of the sketch.
///
/// Exact: a line stays a line, a circle and an ellipse become a circle, an ellipse, or a line when they stand across the
/// plane, and a spline stays a spline with the same knots. A spline that is a circle within 0.000002 mm, there or in space,
/// such as a coil seen along its axis, becomes that circle; however often it goes around, it comes once. So does a spline that
/// turns and runs back over itself, as the edge between two pipes does, seen across the plane of both axes. An edge that
/// covers no more than 0.00001 mm of the plane is a point.
///
/// An `Argument` for a frame that is none or a curve that is not made of numbers. What lies farther than a thousand
/// kilometres from the origin is refused.
pub fn project(place: &Frame, edge: &Segment) -> Result<Shadow> {
    project_along(place, edge, straight(place))
}

/// As [`project`], in any light: along a direction that need not be square to the plane, or from a point. From a point an
/// arc becomes an exact spline of degree 2, unless it is a circle on the plane too.
///
/// Refused for light along the plane, and for a curve that is not wholly before the point from which the light comes.
pub fn project_along(place: &Frame, edge: &Segment, look: Look) -> Result<Shadow> {
    let light = Light::new(place, look)?;
    light.shadow(edge)
}

/// Where a point falls on the plane of a sketch, in its coordinates. Refused as [`project_along`] says.
pub fn project_point(place: &Frame, p: Vec3, look: Look) -> Result<Vec3> {
    Light::new(place, look)?.point(p)
}

/// Any curves on the plane of a sketch, each as [`project_along`] puts it there. What lies on another one comes once: of
/// curves that cover each other in part the longer one stays whole, and the other one gives only the rest.
pub fn project_curves(place: &Frame, curves: &[Segment], look: Look) -> Result<Taken> {
    let light = Light::new(place, look)?;
    light.all(curves.iter().zip(0..).map(|(curve, number)| (curve, vec![Part::Curve(number)])))
}

/// Corners of a body, by their numbers, as points of a sketch. Refused for a number that the body does not have.
pub fn project_corners(model: &Model, corners: &[u32], place: &Frame, look: Look) -> Result<Taken> {
    let light = Light::new(place, look)?;
    let mut points = Vec::with_capacity(corners.len());
    for &number in corners {
        let corner = model.topology.corners.get(number as usize);
        let corner = corner.ok_or_else(|| Error::refused(format!("the body has no corner {number}")))?;
        points.push(Piece { shape: light.point(*corner)?, of: vec![Part::Corner(number)] });
    }
    Ok(Taken::new(Vec::new(), points))
}

/// Light that falls onto the plane of a sketch.
struct Light {
    place: Frame,
    look: Look,
}

impl Light {
    fn new(place: &Frame, look: Look) -> Result<Light> {
        stands(place)?;
        let (look, is_along) = match look {
            Look::Along(way) => {
                let way = way.unit().ok_or_else(|| Error::argument("the direction of the light has no length"))?;
                (Look::Along(way), way.dot(place.z).abs() <= ALONG)
            }
            Look::From(eye) if eye.length().is_finite() => (look, place.local(eye).z.abs() <= FLAT),
            Look::From(_) => return Err(Error::argument("the place from which the light comes is not a number")),
        };
        if let Look::From(eye) = look {
            given(eye)?;
        }
        if is_along {
            return Err(Error::refused("nothing falls onto a plane along which the light runs"));
        }
        Ok(Light { place: *place, look })
    }

    fn point(&self, p: Vec3) -> Result<Vec3> {
        if !p.length().is_finite() {
            return Err(Error::argument("a point is not made of numbers"));
        }
        given(p)?;
        let at = self.place.local(p);
        let (way, share) = match self.look {
            Look::Along(way) => {
                let way = Vec3::new(way.dot(self.place.x), way.dot(self.place.y), way.dot(self.place.z));
                (way, at.z / way.z)
            }
            Look::From(eye) => {
                let eye = self.place.local(eye);
                if (eye.z - at.z) * eye.z.signum() <= FLAT {
                    return Err(Error::refused("a point is not before the place from which the light comes"));
                }
                (at - eye, at.z / (at.z - eye.z))
            }
        };
        Ok(Vec3::new(at.x - way.x * share, at.y - way.y * share, 0.0))
    }

    fn shadow(&self, edge: &Segment) -> Result<Shadow> {
        checked(edge)?;
        let own = as_circle(edge);
        let edge = own.as_ref().unwrap_or(edge);
        let thrown = self.look.throw(&self.place, edge)?;
        let place = || self.point(edge.curve.point((edge.start + edge.end) / 2.0));
        let curve = match thrown.as_slice() {
            [] => return Ok(Shadow::Point(place()?)),
            [one] => as_circle(one).or_else(|| unfolded(one)).unwrap_or_else(|| once_around(one)),
            // Lines that go to and fro
            many => cover(many)?,
        };
        let (low, high) = curve.bounds();
        Ok(if (high - low).length() <= TOUCH { Shadow::Point(place()?) } else { Shadow::Curve(curve) })
    }

    /// The shadows of many curves, each place once.
    fn all<'a>(&self, curves: impl IntoIterator<Item = (&'a Segment, Vec<Part>)>) -> Result<Taken> {
        let (mut found, mut points) = (Vec::new(), Vec::new());
        for (curve, of) in curves {
            match self.shadow(curve)? {
                Shadow::Curve(shape) => found.push(Piece { shape, of }),
                Shadow::Point(shape) => points.push(Piece { shape, of }),
            }
        }
        Ok(Taken::new(found, points))
    }
}

/// A plane that a user gives is a frame, and stands within reach.
fn stands(place: &Frame) -> Result<()> {
    place.check().map_err(Error::argument)?;
    given(place.origin)
}

/// An argument that is no piece of a curve is told apart from one that cannot be projected.
fn checked(curve: &Segment) -> Result<()> {
    curve.check().map_err(Error::argument)?;
    if curve.start == curve.end {
        return Err(Error::argument("a piece of a curve without a length"));
    }
    if let Curve::Spline(spline) = &curve.curve {
        let (first, last) = spline.domain();
        let room = 1e-9 * (last - first);
        if curve.start.min(curve.end) < first - room || curve.start.max(curve.end) > last + room {
            return Err(Error::argument("a piece of a spline goes on beyond its ends"));
        }
    }
    let (low, high) = curve.bounds();
    given(low).and(given(high))
}

/// A circle or an ellipse that is whole but for its last digits goes around exactly once.
fn once_around(curve: &Segment) -> Segment {
    let turn = curve.end - curve.start;
    match curve.curve {
        Curve::Circle { .. } | Curve::Ellipse { .. } if (turn.abs() - TAU).abs() < 1e-12 => {
            Segment { end: curve.start + TAU.copysign(turn), ..curve.clone() }
        }
        _ => curve.clone(),
    }
}

/// The one line that lines on one line cover together.
fn cover(lines: &[Segment]) -> Result<Segment> {
    let ends: Vec<Vec3> = lines.iter().flat_map(|line| [line.start_point(), line.end_point()]).collect();
    let farthest = |from: Vec3| {
        let far = |p: &&Vec3| (**p - from).length();
        ends.iter().max_by(|a, b| far(a).total_cmp(&far(b))).copied().unwrap_or(from)
    };
    let from = farthest(ends[0]);
    crate::plane::line(from, farthest(from))
}
