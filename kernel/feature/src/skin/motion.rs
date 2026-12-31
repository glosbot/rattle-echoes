// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How the plane of an outline moves along a path: one `Ride` for each piece of the path.
//!
//! The points of the outline keep their coordinates x and y in the plane, so three curves say everything: one for its
//! origin and one for each axis. On lines and arcs they are exact. Elsewhere they follow the plane within a small distance, see `walk`.
//!
//! The plane keeps its angle to the path and never turns around it more than the bends of the path ask for, unless
//! there is a twist. That is an assumption. For a round outline around a path in one plane there is no other way.

use super::curves::evened;
use super::ring::{Piece, SMOOTH};
use super::turned;
use super::walk::Walk;
use crate::checks::missing;
use crate::outline::SAME;
use crate::sweep::Sweep;
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::PI;
use std::sync::Arc;

/// Directions closer than this, in radians, are one, and the outline is not turned between them. 10 mm beside the path
/// that moves the end of the body by 0.001 mm.
pub(crate) const STRAIGHT: f64 = 1e-4;

#[derive(Clone)]
pub(crate) struct Ride {
    pub kind: Kind,
    /// The plane at the start, before a corner of the path cuts it slantwise.
    pub start: Matrix,
    /// Its origin, its x and its y along the way. They have the same knots, from 0 to 1, and the same weights.
    pub curves: [Spline; 3],
    /// It goes on from the ride before without a corner.
    pub smooth: bool,
}

#[derive(Clone)]
pub(crate) enum Kind {
    /// Along a line by this much, with these sizes at both ends.
    Push {
        by: Vec3,
        sizes: [f64; 2],
    },
    /// Around the z axis of the frame by an angle.
    Turn(Frame, f64),
    /// Along an arc, without turning.
    Shift(Segment),
    Free,
    /// Around the z axis of a frame and at the same time along it or away from it.
    Wound(Frame),
}

impl Ride {
    /// Straight on from a plane, without a corner.
    pub fn push(by: Vec3, start: Matrix) -> Ride {
        let end = Matrix { origin: start.origin + by, ..start };
        Ride { kind: Kind::Push { by, sizes: [1.0; 2] }, start, curves: pushed(&[start, end]), smooth: true }
    }

    /// A push or a turn walked from its end to its start.
    pub fn reversed(&self) -> Result<Ride> {
        let start = self.at(1.0);
        match &self.kind {
            Kind::Push { by, .. } => Ok(Ride::push(-*by, start)),
            Kind::Turn(axis, angle) => {
                let back = Frame::new(axis.origin, -axis.z, axis.x);
                Ok(Ride::turn(&back.ok_or_else(|| Error::broken("a turn without an axis"))?, *angle, start))
            }
            _ => Err(missing("walking this ride backwards")),
        }
    }

    /// On from a plane, around the z axis of a frame by an angle, without a corner.
    pub fn turn(axis: &Frame, angle: f64, start: Matrix) -> Ride {
        Ride { kind: Kind::Turn(*axis, angle), start, curves: turning(axis, angle, &start), smooth: true }
    }

    /// The plane behind a share of the way: of its angle on an arc, otherwise of the knots.
    pub fn at(&self, share: f64) -> Matrix {
        match &self.kind {
            Kind::Turn(axis, angle) => around(axis, angle * share, &self.start),
            Kind::Shift(arc) => {
                let way = arc.curve.point(arc.start + (arc.end - arc.start) * share) - arc.start_point();
                Matrix { origin: self.start.origin + way, ..self.start }
            }
            Kind::Push { .. } | Kind::Free | Kind::Wound(_) => {
                let [origin, x, y] = &self.curves;
                plane(origin.point(share), x.point(share), y.point(share))
            }
        }
    }

    /// The plane at a place of the knots, and how fast its origin and its axes move there.
    pub fn moving(&self, v: f64) -> (Matrix, Matrix) {
        let [origin, x, y] = [0, 1, 2].map(|i: usize| self.curves[i].derivatives(v));
        (plane(origin[0], x[0], y[0]), Matrix { origin: origin[1], x: x[1], y: y[1], z: Vec3::ZERO })
    }

    /// The way of one point of the outline. None when it stays where it is.
    pub fn way(&self, p: Vec3) -> Option<Segment> {
        let from = self.start.point(p);
        match &self.kind {
            Kind::Push { .. } => {
                let (from, to) = (self.at(0.0).point(p), self.at(1.0).point(p));
                let curve = Curve::Line { origin: from, direction: (to - from).unit()? };
                Some(Segment { curve, start: 0.0, end: (to - from).length() })
            }
            Kind::Turn(axis, angle) => {
                let middle = axis.origin + axis.z * (from - axis.origin).dot(axis.z);
                let radius = (from - middle).length();
                if radius <= SAME {
                    return None;
                }
                let frame = Frame::new(middle, axis.z, from - middle)?;
                Some(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: *angle })
            }
            Kind::Shift(arc) => {
                let Curve::Circle { frame, radius } = &arc.curve else { return None };
                let frame = Frame { origin: frame.origin + (from - arc.start_point()), ..*frame };
                Some(Segment { curve: Curve::Circle { frame, radius: *radius }, start: arc.start, end: arc.end })
            }
            Kind::Free | Kind::Wound(_) => {
                let [origin, x, y] = &self.curves;
                let points = (0..origin.points.len())
                    .map(|k| origin.points[k] + x.points[k] * p.x + y.points[k] * p.y)
                    .collect();
                let curve = Curve::Spline(Arc::new(Spline { points, ..origin.clone() }));
                Some(Segment { curve, start: 0.0, end: 1.0 })
            }
        }
    }
}

/// The plane with this origin and these axes, which can have any length.
pub(crate) fn plane(origin: Vec3, x: Vec3, y: Vec3) -> Matrix {
    let z = x.cross(y).unit().map_or(Vec3::ZERO, |z| z * x.length());
    Matrix { x, y, z, origin }
}

/// A plane turned around the z axis of a frame.
fn around(axis: &Frame, angle: f64, plane: &Matrix) -> Matrix {
    let turn = |v: Vec3| turned_by(axis.z, angle, v);
    Matrix {
        x: turn(plane.x),
        y: turn(plane.y),
        z: turn(plane.z),
        origin: axis.origin + turn(plane.origin - axis.origin),
    }
}

/// A direction turned around an axis of length 1.
pub(crate) fn turned_by(axis: Vec3, angle: f64, v: Vec3) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    let along = axis * v.dot(axis);
    along + (v - along) * cos + axis.cross(v) * sin
}

/// How a piece of the path follows the one before it.
struct Joint {
    smooth: bool,
    /// The directions before and behind it, when the outline turns there.
    turn: Option<(Vec3, Vec3)>,
}

impl Joint {
    fn pass(&self, plane: &Matrix, corner: Vec3) -> Matrix {
        let Some((one, two)) = self.turn else { return *plane };
        let turn = |v: Vec3| turned(one, two, v);
        Matrix { x: turn(plane.x), y: turn(plane.y), z: turn(plane.z), origin: corner + turn(plane.origin - corner) }
    }

    /// In a corner the body is cut half way between both directions, as the frame of a picture is.
    fn cut(&self, plane: Matrix, way: Vec3, corner: Vec3) -> Matrix {
        let Some((one, two)) = self.turn else { return plane };
        let normal = one + two;
        let push = |v: Vec3| way * (v.dot(normal) / way.dot(normal));
        self::plane(plane.origin + push(corner - plane.origin), plane.x - push(plane.x), plane.y - push(plane.y))
    }
}

/// The rides of a sweep in their order, and whether the last one leads back to the first. `reach` is the greatest
/// distance of the outline from the origin of its plane.
pub(crate) fn rides(step: &Sweep, reach: f64) -> Result<(Vec<Ride>, bool)> {
    let (path, closed) = path(step)?;
    if closed && step.scale != 1.0 {
        return Err(Error::refused("an outline that changes its size cannot come back to its start"));
    }
    if path[0].at(0.0).1.dot(step.place.z).abs() < STRAIGHT {
        return Err(Error::refused("the path begins in the plane of the outline and does not leave it"));
    }
    let count = path.len();
    let whole: f64 = path.iter().map(|piece| piece.length).sum();
    let mut joints = Vec::new();
    for (i, piece) in path.iter().enumerate() {
        joints.push(if i > 0 || closed {
            joint(step, &path[(i + count - 1) % count], piece)?
        } else {
            Joint { smooth: false, turn: None }
        });
    }
    let first = Matrix { x: step.place.x, y: step.place.y, z: step.place.z, origin: step.place.origin };
    let mut now = first;
    let mut rides = Vec::new();
    for (i, piece) in path.iter().enumerate() {
        let (corner, end) = (piece.segment.start_point(), piece.segment.end_point());
        if i > 0 {
            now = joints[i].pass(&now, corner);
        }
        let share = |length: f64| 1.0 + (step.scale - 1.0) * length / whole;
        let sizes = [share(piece.from), if i + 1 < count { share(piece.from + piece.length) } else { step.scale }];
        let start = sized(&now, corner, sizes[0]);
        let even = sizes[0] == sizes[1];
        let (kind, curves) = match &piece.segment.curve {
            Curve::Line { .. } if step.twist == 0.0 => {
                let by = end - corner;
                let way = piece.at(0.0).1;
                now.origin = now.origin + by;
                let ends = [
                    joints[i].cut(start, way, corner),
                    if i + 1 < count || closed {
                        joints[(i + 1) % count].cut(sized(&now, end, sizes[1]), way, end)
                    } else {
                        sized(&now, end, sizes[1])
                    },
                ];
                (Kind::Push { by, sizes }, pushed(&ends))
            }
            Curve::Circle { frame, .. } if !step.keeps_direction && step.twist == 0.0 && even => {
                let angle = piece.segment.end - piece.segment.start;
                now = around(frame, angle, &now);
                (Kind::Turn(*frame, angle), turning(frame, angle, &start))
            }
            _ => {
                let curve = evened(&piece.segment.to_spline());
                let parts = parts(&curve)?;
                if step.keeps_direction && even {
                    now.origin = now.origin + (end - corner);
                    let round = matches!(piece.segment.curve, Curve::Circle { .. });
                    let kind = if round { Kind::Shift(piece.segment.clone()) } else { Kind::Free };
                    (kind, shifted(&curve, &start))
                } else {
                    let walk = Walk {
                        turns: !step.keeps_direction,
                        twist: step.twist * piece.length / whole,
                        sizes,
                        length: piece.length,
                        reach,
                    };
                    let (curves, last) = walk.along(&parts, &now)?;
                    now = last;
                    (Kind::Free, curves)
                }
            }
        };
        rides.push(Ride { kind, start, curves, smooth: joints[i].smooth });
    }
    if closed {
        let corner = path[0].segment.start_point();
        let back = joints[0].pass(&now, corner);
        let off =
            (back.origin - first.origin).length() + reach * ((back.x - first.x).length() + (back.y - first.y).length());
        if off > SAME {
            let way = path[0].at(0.0).1;
            let angle = back.x.cross(first.x).dot(way).atan2(back.x.dot(first.x));
            // Along a smooth path it is turned back evenly on the way, so that it meets itself
            let is_plain = step.twist == 0.0 && angle.abs() * reach > SAME;
            if is_plain && !step.keeps_direction && joints.iter().all(|joint| joint.turn.is_none()) {
                return self::rides(&Sweep { twist: angle, ..*step }, reach);
            }
            let angle = angle.to_degrees();
            let text = format!("a closed path that brings the outline back turned by {angle:.3} degrees");
            return Err(missing(&text));
        }
    }
    Ok((rides, closed))
}

/// The curves of a path that have a length, one behind the other. `name` is what errors call it.
pub(crate) fn chain(path: &[Segment], name: &str) -> Result<Vec<Segment>> {
    let mut segments: Vec<Segment> = Vec::new();
    for segment in path {
        if !crate::checks::in_reach(segment) {
            return Err(Error::argument(format!("a point of {name} is not a finite number below 1e9 mm")));
        }
        let length = Piece::new(segment.clone(), 0.0).length;
        if !length.is_finite() {
            return Err(Error::refused(format!("a point of {name} is not a finite number")));
        }
        if length > SAME {
            segments.push(segment.clone());
        }
    }
    if segments.is_empty() {
        return Err(Error::refused(format!("{name} has no curves")));
    }
    for pair in segments.windows(2) {
        let gap = (pair[1].start_point() - pair[0].end_point()).length();
        if gap > 2.0 * SAME {
            return Err(Error::refused(format!("{name} is open: {gap} mm between two of its curves")));
        }
    }
    Ok(segments)
}

/// The pieces one behind the other, with the lengths at which they begin.
pub(crate) fn pieces(segments: &[Segment]) -> Vec<Piece> {
    let mut length = 0.0;
    let mut pieces = Vec::new();
    for segment in segments {
        let piece = Piece::new(segment.clone(), length);
        length += piece.length;
        pieces.push(piece);
    }
    pieces
}

/// The pieces of the path, from the plane of the outline on, and whether it leads back to its start.
fn path(step: &Sweep) -> Result<(Vec<Piece>, bool)> {
    let mut segments = chain(step.path, "the path")?;
    let (start, end) = (segments[0].start_point(), segments[segments.len() - 1].end_point());
    let beside = |p: Vec3| step.place.local(p).z.abs();
    if beside(start) > SAME {
        if beside(end) > SAME {
            let text = format!("a path that begins {} mm beside the plane of the outline", beside(start));
            return Err(missing(&text));
        }
        segments = segments.iter().rev().map(Segment::reversed).collect();
    }
    Ok((pieces(&segments), (start - end).length() <= SAME))
}

fn joint(step: &Sweep, before: &Piece, behind: &Piece) -> Result<Joint> {
    let (one, two) = (before.at(before.length).1, behind.at(0.0).1);
    let angle = angle(one, two);
    let is_line = |piece: &Piece| matches!(piece.segment.curve, Curve::Line { .. });
    if angle < STRAIGHT || step.keeps_direction {
        return Ok(Joint { smooth: angle < SMOOTH, turn: None });
    }
    if !(is_line(before) && is_line(behind)) {
        return Err(corner(angle));
    }
    if step.twist != 0.0 || step.scale != 1.0 {
        return Err(missing("a sweep that turns or grows on a path with corners"));
    }
    if angle > PI - SMOOTH {
        return Err(Error::refused("the path goes back the way it came"));
    }
    Ok(Joint { smooth: angle < SMOOTH, turn: Some((one, two)) })
}

/// The angle between two directions.
pub(crate) fn angle(one: Vec3, two: Vec3) -> f64 {
    one.cross(two).length().atan2(one.dot(two))
}

pub(crate) fn corner(angle: f64) -> Error {
    missing(&format!("a path with a corner of {:.3} degrees beside a curve", angle.to_degrees()))
}

/// The plane with its real size: it grows around the point of the path.
fn sized(plane: &Matrix, middle: Vec3, size: f64) -> Matrix {
    if size == 1.0 {
        return *plane;
    }
    Matrix { x: plane.x * size, y: plane.y * size, z: plane.z * size, origin: middle + (plane.origin - middle) * size }
}

fn pushed(ends: &[Matrix; 2]) -> [Spline; 3] {
    let line = |of: fn(&Matrix) -> Vec3| Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 1.0],
        points: ends.iter().map(of).collect(),
        weights: Vec::new(),
    };
    [line(|m| m.origin), line(|m| m.x), line(|m| m.y)]
}

pub(crate) fn turning(axis: &Frame, angle: f64, start: &Matrix) -> [Spline; 3] {
    let circle = Curve::Circle { frame: Frame::WORLD, radius: 1.0 };
    let arc = evened(&Segment { curve: circle, start: 0.0, end: angle }.to_spline());
    // Of a control point x and y take the places of cosine and sine
    let curve = |middle: Vec3, v: Vec3| {
        let along = axis.z * v.dot(axis.z);
        let points = arc.points.iter().map(|p| middle + along + (v - along) * p.x + axis.z.cross(v) * p.y);
        Spline { points: points.collect(), ..arc.clone() }
    };
    [curve(axis.origin, start.origin - axis.origin), curve(Vec3::ZERO, start.x), curve(Vec3::ZERO, start.y)]
}

pub(crate) fn shifted(path: &Spline, start: &Matrix) -> [Spline; 3] {
    let from = path.points[0];
    let still = |v: Vec3| Spline { points: vec![v; path.points.len()], ..path.clone() };
    let origin = path.points.iter().map(|p| start.origin + (*p - from)).collect();
    [Spline { points: origin, ..path.clone() }, still(start.x), still(start.y)]
}

/// The smooth parts of a curve. A corner between them is not possible.
pub(crate) fn parts(curve: &Spline) -> Result<Vec<Spline>> {
    let mut ends = vec![0.0];
    for (i, &knot) in curve.knots.iter().enumerate() {
        let last = ends[ends.len() - 1];
        if knot > last && knot < 1.0 && curve.knots[i..].iter().take_while(|k| **k == knot).count() >= curve.degree {
            ends.push(knot);
        }
    }
    ends.push(1.0);
    let parts: Vec<Spline> = ends.windows(2).map(|ends| curve.piece(ends[0], ends[1])).collect();
    for (i, pair) in parts.windows(2).enumerate() {
        let (one, two) = (pair[0].derivatives(ends[i + 1])[1], pair[1].derivatives(ends[i + 1])[1]);
        let angle = angle(one, two);
        if angle > STRAIGHT {
            return Err(corner(angle));
        }
    }
    Ok(parts)
}
