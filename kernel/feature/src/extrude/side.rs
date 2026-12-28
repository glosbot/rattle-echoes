// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One side of an outline that moves outwards while it rises.
//!
//! At the height h the side lies `speed * h` millimetres outside of where it began, measured square to its curve, and
//! goes on behind its old ends on its own curve: a line straight, an arc on its circle, an ellipse on its ellipse, a
//! spline as its first and its last piece go on. The parameter u of a side always grows along the walk with the area
//! on the left.

use geom::{Curve, Segment};
use num::{Error, Result, Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Line,
    Arc,
    /// An ellipse or a spline.
    Free,
}

#[derive(Clone, Debug)]
pub(crate) struct Side {
    pub curve: Curve,
    /// 1 when the walk follows the parameter of the curve, -1 when it runs against it.
    pub sense: f64,
    pub kind: Kind,
    /// Millimetres outwards for each millimetre of height.
    pub speed: f64,
    /// The first and the last u where the outline has its own size.
    pub span: [f64; 2],
    /// Millimetres for one step of u, about.
    pub size: f64,
    /// Its piece among those of the outline.
    pub number: usize,
}

/// Places of a curve that are compared to find where it bends most.
const LOOK: usize = 400;

pub(crate) fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.y)
}

/// To the right of a direction, where the outside lies.
pub(crate) fn right(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}

impl Side {
    pub fn new(piece: &Segment, speed: f64, number: usize) -> Result<Side> {
        let sense = if piece.end < piece.start { -1.0 } else { 1.0 };
        let span = [piece.start * sense, piece.end * sense];
        let kind = match piece.curve {
            Curve::Line { .. } => Kind::Line,
            Curve::Circle { .. } => Kind::Arc,
            _ => Kind::Free,
        };
        let size = match &piece.curve {
            Curve::Line { .. } => 1.0,
            Curve::Circle { radius, .. } => *radius,
            _ => piece.length() / (span[1] - span[0]),
        };
        if !(size > 0.0 && size.is_finite() && speed.is_finite()) {
            return Err(Error::refused("a side of the outline has no length"));
        }
        Ok(Side { curve: piece.curve.clone(), sense, kind, speed, span, size, number })
    }

    /// The point where the outline has its own size, with the first and the second derivative.
    pub fn own(&self, u: f64) -> [Vec2; 3] {
        let [p, first, second] = self.curve.derivatives(u * self.sense);
        [flat(p), flat(first) * self.sense, flat(second)]
    }

    /// The direction out of the area.
    pub fn out(&self, u: f64) -> Vec2 {
        right(self.own(u)[1]).unit().unwrap_or(Vec2::ZERO)
    }

    /// How strongly the curve bends to the left, in 1/mm: above 0 it gets longer when it moves outwards.
    pub fn bend(&self, u: f64) -> f64 {
        if self.kind == Kind::Line {
            return 0.0;
        }
        let [_, first, second] = self.own(u);
        first.cross(second) / first.length().powi(3)
    }

    /// How many times as long a small piece is at the height h; below 0 the side has folded over there.
    pub fn stretch(&self, u: f64, h: f64) -> f64 {
        1.0 + self.bend(u) * self.speed * h
    }

    pub fn at(&self, u: f64, h: f64) -> Vec2 {
        let [p, first, _] = self.own(u);
        p + right(first).unit().unwrap_or(Vec2::ZERO) * (self.speed * h)
    }

    /// The place at a height, its derivative by u, and the one by h.
    pub fn moving(&self, u: f64, h: f64) -> [Vec2; 3] {
        let [p, first, second] = self.own(u);
        let length = first.length();
        let out = right(first) / length;
        let stretch = 1.0 + first.cross(second) / (length * length * length) * self.speed * h;
        [p + out * (self.speed * h), first * stretch, out * self.speed]
    }

    pub fn direction(&self, u: f64) -> Vec2 {
        self.own(u)[1].unit().unwrap_or(Vec2::ZERO)
    }

    /// After so much of u the side is at the same place again.
    pub fn period(&self) -> Option<f64> {
        self.curve.period()
    }

    /// For a point and a height: the u on whose way out it lies, between `low` and `high` where there are several, and
    /// how far outside of the side it is. `None` where no way out of this side leads through it.
    pub fn foot(&self, p: Vec2, h: f64, [low, high]: [f64; 2]) -> Option<(f64, f64)> {
        let point = Vec3::new(p.x, p.y, 0.0);
        let near = |u: f64| {
            let Some(period) = self.period() else { return u };
            let middle = (low + high) / 2.0;
            u + ((middle - u) / period).round() * period
        };
        match &self.curve {
            Curve::Line { .. } => {
                let u = self.curve.nearest(point) * self.sense;
                Some((u, (p - self.own(u)[0]).dot(self.out(u)) - self.speed * h))
            }
            Curve::Circle { frame, radius } => {
                let u = near(self.curve.nearest(point) * self.sense);
                let far = (p - flat(frame.origin)).length() - radius;
                Some((u, far * self.turn() - self.speed * h))
            }
            _ => {
                let u = near(self.nearest(point, [low, high]));
                let [own, first, _] = self.own(u);
                let way = p - own;
                let aside = way.dot(first) / first.length();
                (aside.abs() < 1e-6 * (1.0 + way.length())).then(|| (u, way.dot(self.out(u)) - self.speed * h))
            }
        }
    }

    /// The nearest place of an ellipse or a spline between two u. A spline is searched as far as it was drawn; behind
    /// that the walk goes on along its first or its last piece.
    fn nearest(&self, point: Vec3, [low, high]: [f64; 2]) -> f64 {
        let ordered = |a: f64, b: f64| if self.sense < 0.0 { [b * self.sense, a * self.sense] } else { [a, b] };
        let search = |[start, end]: [f64; 2]| {
            let whole = Segment { curve: self.curve.clone(), start, end };
            whole.nearest(point) * self.sense
        };
        let Curve::Spline(spline) = &self.curve else { return search(ordered(low, high)) };
        let (first, last) = spline.domain();
        let [first, last] = ordered(first, last);
        if low >= first && high <= last {
            return search(ordered(low, high));
        }
        let (start, end) = (low.clamp(first, last), high.clamp(first, last));
        let mut u = if start < end { search(ordered(start, end)) } else { start };
        // Newton's steps to where the way to the point is square to the curve
        for _ in 0..30 {
            let [own, first, second] = self.own(u);
            let way = flat(point) - own;
            let slope = first.dot(first) - way.dot(second);
            if slope <= 0.0 {
                break;
            }
            let next = (u + way.dot(first) / slope).clamp(low, high);
            if (next - u).abs() < 1e-15 * (1.0 + u.abs()) {
                break;
            }
            u = next;
        }
        u
    }

    /// 1 where the area lies inside an arc, -1 where it lies around it.
    pub fn turn(&self) -> f64 {
        match &self.curve {
            Curve::Circle { frame, .. } => frame.z.z.signum() * self.sense,
            _ => 0.0,
        }
    }

    /// The height at which the side has folded into a point at u, if it ever does.
    pub fn folds(&self, u: f64) -> Option<f64> {
        let rate = self.bend(u) * self.speed;
        (rate < 0.0).then(|| -1.0 / rate)
    }

    /// Where an ellipse or a spline begins to fold between two ends and below a height: u and the height. Only the
    /// lowest one; not at the ends.
    pub fn first_fold(&self, [low, high]: [f64; 2], below: f64) -> Option<(f64, f64)> {
        if self.kind != Kind::Free || self.speed == 0.0 {
            return None;
        }
        let rate = |u: f64| -self.bend(u) * self.speed;
        let step = (high - low) / LOOK as f64;
        let mut best: Option<(f64, f64)> = None;
        for i in 1..LOOK {
            let u = low + step * i as f64;
            if best.is_none_or(|(_, most)| rate(u) > most) {
                best = Some((u, rate(u)));
            }
        }
        let (middle, _) = best?;
        // Golden section between the places beside the best one
        let (mut a, mut b) = ((middle - step).max(low), (middle + step).min(high));
        let part = (5f64.sqrt() - 1.0) / 2.0;
        for _ in 0..60 {
            let (c, d) = (b - (b - a) * part, a + (b - a) * part);
            if rate(c) > rate(d) { b = d } else { a = c }
        }
        let u = (a + b) / 2.0;
        // The largest value at an end belongs to the corner there
        let edge = 1e-6 * (high - low);
        let most = rate(u);
        (most > 0.0 && 1.0 / most < below && u - low > edge && high - u > edge).then(|| (u, 1.0 / most))
    }

    /// The side at a height as a curve, walked the same way.
    pub fn piece(&self, [low, high]: [f64; 2], h: f64) -> Result<Segment> {
        let by = self.speed * h;
        let [start, end] = [low * self.sense, high * self.sense];
        if by == 0.0 {
            return Ok(Segment { curve: self.curve.clone(), start, end });
        }
        match &self.curve {
            Curve::Line { direction, .. } => {
                let p = self.at(low, h);
                let direction = *direction * self.sense;
                let curve = Curve::Line { origin: Vec3::new(p.x, p.y, 0.0), direction };
                Ok(Segment { curve, start: 0.0, end: high - low })
            }
            Curve::Circle { frame, radius } => {
                let radius = radius + self.turn() * by;
                if radius <= 0.0 {
                    return Err(Error::broken("an arc is walked behind its centre"));
                }
                Ok(Segment { curve: Curve::Circle { frame: *frame, radius }, start, end })
            }
            _ => super::ruled::beside(self, [low, high], h),
        }
    }
}

/// Why a walk ends.
pub(crate) enum Stop {
    Failed(Error),
    /// This side has to be cut in two at this parameter, because it folds there.
    Fold(usize, f64),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Stop {
        Stop::Failed(error)
    }
}

/// The error for corners that no curve reaches any more.
pub(crate) fn apart() -> Error {
    Error::refused("with this taper two neighbouring sides of the outline do not meet any more")
}
