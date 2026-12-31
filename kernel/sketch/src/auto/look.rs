// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a sketch looks like where it is now.

use crate::solver::{CurveId, Entity, PointId, Shape, Size, Sketch};
use geom::Spline;
use num::{Vec2, Vec3};
use std::f64::consts::{PI, TAU};

impl Sketch {
    pub(super) fn at(&self, point: PointId) -> Vec2 {
        self.points[point].at
    }

    /// The points to which a rule can refer.
    pub(super) fn in_plane(&self) -> impl Iterator<Item = PointId> + '_ {
        (0..self.points.len()).filter(|&point| !self.points[point].outside)
    }

    pub(super) fn ends(&self, curve: CurveId) -> Option<(PointId, PointId)> {
        match self.curves[curve].shape {
            Shape::Line { start, end } => Some((start, end)),
            _ => None,
        }
    }

    /// The lines that have a length.
    pub(super) fn lines(&self) -> Vec<CurveId> {
        (0..self.curves.len()).filter(|&curve| self.way(curve).is_some()).collect()
    }

    /// The direction of a line or of the first axis of an ellipse.
    pub(super) fn way(&self, curve: CurveId) -> Option<Vec2> {
        match self.curves[curve].shape {
            Shape::Line { start, end } => (self.at(end) - self.at(start)).unit(),
            Shape::Ellipse { direction, .. } => Some(Vec2::new(direction.cos(), direction.sin())),
            _ => None,
        }
    }

    pub(super) fn long(&self, line: CurveId) -> f64 {
        self.ends(line).map_or(0.0, |(a, b)| (self.at(b) - self.at(a)).length())
    }

    /// The centre and the radius of a circle or an arc.
    pub(super) fn wheel(&self, curve: CurveId) -> Option<(PointId, f64)> {
        match self.curves[curve].shape {
            Shape::Circle { centre, radius } => Some((centre, radius)),
            Shape::Arc { centre, start, .. } => Some((centre, (self.at(start) - self.at(centre)).length())),
            _ => None,
        }
    }

    /// Whether a point belongs to a curve already.
    pub(super) fn owns(&self, curve: CurveId, point: PointId) -> bool {
        self.curves[curve].shape.points().contains(&point)
    }

    /// Whether neither of two things can move.
    pub(super) fn are_fixed(&self, one: CurveId, two: CurveId) -> bool {
        self.curves[one].fixed && self.curves[two].fixed
    }

    /// How far a point lies from a curve, when the nearest place is on the drawn piece of it. A place closer to one of its
    /// ends than `room` does not count.
    pub(super) fn beside(&self, point: PointId, curve: CurveId, room: f64) -> Option<f64> {
        let p = self.at(point);
        match self.curves[curve].shape {
            Shape::Line { start, end } => {
                let (a, way) = (self.at(start), self.way(curve)?);
                let along = (p - a).dot(way);
                (along > room && along < (self.at(end) - a).length() - room).then(|| (p - a).cross(way).abs())
            }
            Shape::Circle { centre, radius } => Some(((p - self.at(centre)).length() - radius).abs()),
            Shape::Arc { centre, start, end } => {
                let (middle, radius) = (self.at(centre), (self.at(start) - self.at(centre)).length());
                let angle = |q: Vec2| (q - middle).y.atan2((q - middle).x);
                let from_start = |q: Vec2| (angle(q) - angle(self.at(start))).rem_euclid(TAU);
                let (own, last, edge) = (from_start(p), from_start(self.at(end)), room / radius);
                (own > edge && own < last - edge).then(|| ((p - middle).length() - radius).abs())
            }
            Shape::Unknown { .. } => None,
            _ => {
                let near_end = |end: &PointId| (self.at(*end) - p).length() <= room;
                let shape = &self.curves[curve].shape;
                let own = shape.points();
                // The curve stays within the box of its points, but for a bulge that is no larger than the box
                let size = |of: fn(Vec2) -> f64| {
                    let all = own.iter().map(|&q| of(self.at(q)));
                    all.fold((f64::INFINITY, -f64::INFINITY), |(low, high), x| (low.min(x), high.max(x)))
                };
                let (x, y) = (size(|q| q.x), size(|q| q.y));
                let bulge = match shape {
                    Shape::Ellipse { first, second, .. } => first.max(*second),
                    _ => (x.1 - x.0).max(y.1 - y.0),
                } + room;
                let is_far = |value: f64, (low, high): (f64, f64)| value < low - bulge || value > high + bulge;
                if own.iter().any(near_end) || is_far(p.x, x) || is_far(p.y, y) {
                    return None;
                }
                let size = Size::Reach { from: Entity::Point(point), from_far: false, to: curve, far: false };
                self.measure(&size).ok()
            }
        }
    }

    /// The middle of a line or an arc.
    pub(super) fn middle(&self, curve: CurveId) -> Option<Vec2> {
        match self.curves[curve].shape {
            Shape::Line { start, end } => Some((self.at(start) + self.at(end)) / 2.0),
            Shape::Arc { centre, start, end } => {
                let (middle, a, b) = (self.at(centre), self.at(start), self.at(end));
                let from = (a - middle).y.atan2((a - middle).x);
                let sweep = ((b - middle).y.atan2((b - middle).x) - from).rem_euclid(TAU);
                let angle = from + sweep / 2.0;
                Some(middle + Vec2::new(angle.cos(), angle.sin()) * (a - middle).length())
            }
            _ => None,
        }
    }

    /// The direction, up to its sign, in which a curve runs through one of its ends.
    pub(super) fn heading(&self, curve: CurveId, end: PointId) -> Option<Vec2> {
        let turned = |v: Vec2| Vec2::new(-v.y, v.x);
        match &self.curves[curve].shape {
            Shape::Line { .. } => self.way(curve),
            Shape::Arc { centre, .. } => (self.at(end) - self.at(*centre)).unit().map(turned),
            Shape::Ellipse { centre, first, second, .. } => {
                let x = self.way(curve)?;
                let out = self.at(end) - self.at(*centre);
                // The gradient of the equation of the ellipse
                let normal = x * (out.dot(x) / (first * first)) + turned(x) * (out.dot(turned(x)) / (second * second));
                normal.unit().map(turned)
            }
            Shape::Control { points, .. } => {
                let near = if points.first() == Some(&end) { points.get(1) } else { points.iter().rev().nth(1) };
                (self.at(*near?) - self.at(end)).unit()
            }
            Shape::Fitted { points, start, end: last, .. } => {
                let places: Vec<Vec3> = points.iter().map(|&p| Vec3::new(self.at(p).x, self.at(p).y, 0.0)).collect();
                let given = [start, last].map(|angle| angle.map(|angle| Vec3::new(angle.cos(), angle.sin(), 0.0)));
                let spline = Spline::fitted(&places, false, given).ok()?;
                let (first, end_of) = spline.domain();
                let way = spline.derivatives(if points.first() == Some(&end) { first } else { end_of })[1];
                Vec2::new(way.x, way.y).unit()
            }
            _ => None,
        }
    }

    /// The end points of a curve that has some.
    pub(super) fn tips(&self, curve: CurveId) -> Vec<PointId> {
        match &self.curves[curve].shape {
            Shape::Line { start, end } | Shape::Arc { start, end, .. } | Shape::Exact { start, end, .. } => {
                vec![*start, *end]
            }
            Shape::Ellipse { ends: Some((start, end)), .. } => vec![*start, *end],
            Shape::Fitted { points, closed: false, .. } | Shape::Control { points, closed: false, .. } => {
                points.first().into_iter().chain(points.last()).copied().collect()
            }
            _ => Vec::new(),
        }
    }
}

/// The angle between two directions whose signs do not count, from 0 to a quarter turn.
pub fn between(a: Vec2, b: Vec2) -> f64 {
    let angle = a.cross(b).abs().atan2(a.dot(b).abs());
    angle.min(PI / 2.0)
}
