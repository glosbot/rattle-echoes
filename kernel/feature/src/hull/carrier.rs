// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a hull can rest on: points, circles and ellipses, balls, and tubes around circles.
//!
//! A plane with the normal n that comes from outside touches each of them in one place. How far out that is, seen from the
//! origin, is `reach`: the support function. The hull is where the farthest of them holds the plane (Schneider, "Convex
//! Bodies: The Brunn-Minkowski Theory", 1.7), so everything else is a matter of comparing numbers.

use geom::{Curve, Frame, Segment};
use num::Vec3;
use std::f64::consts::TAU;

/// Angles and normals this close to the end of a piece belong to it.
const END: f64 = 1e-9;

/// Something that a plane can rest on.
#[derive(Clone, Debug)]
pub(super) struct Carrier {
    pub shape: Shape,
    /// The normals at which a plane rests on the part that the body has: all n with n · way <= most, for each pair.
    pub normals: Vec<(Vec3, f64)>,
    /// Only the part that the body has counts, not the whole circle or ball. It costs more places to look at, so it is
    /// switched on only where the whole one sticks out.
    pub limited: bool,
}

#[derive(Clone, Debug)]
pub(super) enum Shape {
    Point(Vec3),
    Round(Round),
    Ball { centre: Vec3, radius: f64 },
}

/// A circle or an ellipse, bare or with a tube around it.
#[derive(Clone, Debug)]
pub(super) struct Round {
    /// Its centre, and its axis as z.
    pub frame: Frame,
    /// Along x and along y of the frame.
    pub radii: [f64; 2],
    /// Where the piece begins and how far it goes around, in radians. `None` for the whole of it.
    pub range: Option<(f64, f64)>,
    /// The radius of the tube, 0 for a bare curve.
    pub tube: f64,
}

/// A condition `way · n + rest >= 0` that a normal has to keep.
#[derive(Clone, Copy, Debug)]
pub(super) struct Limit {
    pub way: Vec3,
    pub rest: f64,
}

impl Round {
    /// How far the curve itself reaches along the normal, from its centre.
    fn out(&self, n: Vec3) -> f64 {
        (self.radii[0] * n.dot(self.frame.x)).hypot(self.radii[1] * n.dot(self.frame.y))
    }

    /// Where a plane with this normal touches the curve: the parameter of `point`.
    pub fn angle(&self, n: Vec3) -> f64 {
        (self.radii[1] * n.dot(self.frame.y)).atan2(self.radii[0] * n.dot(self.frame.x))
    }

    pub fn point(&self, t: f64) -> Vec3 {
        let (sin, cos) = t.sin_cos();
        self.frame.origin + self.frame.x * (self.radii[0] * cos) + self.frame.y * (self.radii[1] * sin)
    }

    pub fn tangent(&self, t: f64) -> Vec3 {
        let (sin, cos) = t.sin_cos();
        self.frame.y * (self.radii[1] * cos) - self.frame.x * (self.radii[0] * sin)
    }

    pub fn largest(&self) -> f64 {
        self.radii[0].max(self.radii[1])
    }

    /// Whether the normal runs along the axis, so that a flat side rests on the whole curve.
    pub fn is_flat_on(&self, n: Vec3) -> bool {
        self.out(n) < 1e-9 * self.largest().max(1.0)
    }

    pub fn has_angle(&self, t: f64, more: f64) -> bool {
        self.range.is_none_or(|(from, width)| {
            let part = (t - from).rem_euclid(TAU);
            part <= width + more || part >= TAU - more
        })
    }

    /// The curve as `geom` knows it. An ellipse of `geom` has its larger radius along x; the second value is what the
    /// parameter there is less than here.
    pub fn curve(&self) -> (Curve, f64) {
        let Frame { origin, x, y, z } = self.frame;
        let [a, b] = self.radii;
        if a == b {
            (Curve::Circle { frame: self.frame, radius: a }, 0.0)
        } else if a > b {
            (Curve::Ellipse { frame: self.frame, major: a, minor: b }, 0.0)
        } else {
            let frame = Frame { origin, x: y, y: -x, z };
            (Curve::Ellipse { frame, major: b, minor: a }, std::f64::consts::FRAC_PI_2)
        }
    }

    pub fn segment(&self, from: f64, to: f64) -> Segment {
        let (curve, less) = self.curve();
        Segment { curve, start: from - less, end: to - less }
    }
}

impl Carrier {
    pub fn new(shape: Shape) -> Carrier {
        Carrier { shape, normals: Vec::new(), limited: false }
    }

    /// The largest p · n over all its points p.
    pub fn reach(&self, n: Vec3) -> f64 {
        match &self.shape {
            Shape::Point(p) => p.dot(n),
            Shape::Ball { centre, radius } => centre.dot(n) + radius,
            Shape::Round(round) => round.frame.origin.dot(n) + round.out(n) + round.tube,
        }
    }

    /// Where a plane with this normal touches it. On a circle that lies flat on the plane it is the centre.
    pub fn place(&self, n: Vec3) -> Vec3 {
        match &self.shape {
            Shape::Point(p) => *p,
            Shape::Ball { centre, radius } => *centre + n * *radius,
            Shape::Round(round) => {
                let (x, y) = (round.radii[0] * n.dot(round.frame.x), round.radii[1] * n.dot(round.frame.y));
                let out = x.hypot(y);
                let on = if out > 0.0 {
                    round.frame.x * (round.radii[0] * x / out) + round.frame.y * (round.radii[1] * y / out)
                } else {
                    Vec3::ZERO
                };
                round.frame.origin + on + n * round.tube
            }
        }
    }

    /// Whether the place for this normal is on the part that the body has.
    pub fn has(&self, n: Vec3) -> bool {
        self.has_within(n, END)
    }

    /// The same for a part that is larger by this angle on all sides.
    pub fn has_within(&self, n: Vec3, more: f64) -> bool {
        self.normals.iter().all(|(way, most)| n.dot(*way) <= most + more)
            && self.round().is_none_or(|round| round.is_flat_on(n) || round.has_angle(round.angle(n), more))
    }

    /// Whether it is known where the part ends that the body has.
    pub fn is_part(&self) -> bool {
        !self.normals.is_empty() || self.round().is_some_and(|round| round.range.is_some())
    }

    /// Whether it counts for this normal.
    pub fn holds(&self, n: Vec3) -> bool {
        !self.limited || self.has(n)
    }

    /// The limits between a normal at which it holds and one at which it does not.
    pub fn limits(&self) -> Vec<Limit> {
        if !self.limited {
            return Vec::new();
        }
        let mut found: Vec<Limit> = self.normals.iter().map(|(way, most)| Limit { way: -*way, rest: *most }).collect();
        if let Some((round, (from, width))) = self.round().and_then(|round| Some((round, round.range?))) {
            // The curve goes on past its start where the normal leans along its tangent there
            let ends = [round.tangent(from).unit(), round.tangent(from + width).unit().map(|way| -way)];
            found.extend(ends.into_iter().flatten().map(|way| Limit { way, rest: 0.0 }));
        }
        found
    }

    /// Smooth faces come from balls and tubes; points and bare curves are corners and edges.
    pub fn is_smooth(&self) -> bool {
        match &self.shape {
            Shape::Point(_) => false,
            Shape::Ball { .. } => true,
            Shape::Round(round) => round.tube > 0.0,
        }
    }

    pub fn round(&self) -> Option<&Round> {
        if let Shape::Round(round) = &self.shape { Some(round) } else { None }
    }

    /// Of carriers that touch in the same place the higher rank counts, so that a ball goes before a circle on it.
    pub fn rank(&self) -> u8 {
        match &self.shape {
            Shape::Point(_) => 0,
            Shape::Round(round) if round.tube == 0.0 => 1,
            Shape::Round(_) => 2,
            Shape::Ball { .. } => 3,
        }
    }

    /// Its middle.
    pub fn centre(&self) -> Vec3 {
        match &self.shape {
            Shape::Point(p) => *p,
            Shape::Ball { centre, .. } => *centre,
            Shape::Round(round) => round.frame.origin,
        }
    }

    /// Moves it by a way.
    pub fn shift(&mut self, by: Vec3) {
        match &mut self.shape {
            Shape::Point(p) => *p = *p + by,
            Shape::Ball { centre, .. } => *centre = *centre + by,
            Shape::Round(round) => round.frame.origin = round.frame.origin + by,
        }
    }

    /// The sum with another one: what its planes touch when both are added. Nothing where no plane touches both parts,
    /// and `None` when that sum is no carrier of ours, as for circles around different axes.
    pub fn plus(&self, other: &Carrier) -> Option<Vec<Carrier>> {
        let shapes = match (&self.shape, &other.shape) {
            (Shape::Point(p), other) | (other, Shape::Point(p)) => vec![shifted(other, *p, 0.0)],
            (Shape::Ball { centre, radius }, other) | (other, Shape::Ball { centre, radius }) => {
                if let Shape::Round(round) = other
                    && !round.is_circle()
                {
                    return None;
                }
                vec![shifted(other, *centre, *radius)]
            }
            (Shape::Round(a), Shape::Round(b)) => a.plus(b, [self.limited, other.limited])?,
        };
        let own = |carrier: &Carrier| if carrier.limited { carrier.normals.clone() } else { Vec::new() };
        let normals = [own(self), own(other)].concat();
        let limited = self.limited || other.limited;
        Some(shapes.into_iter().map(|shape| Carrier { shape, normals: normals.clone(), limited }).collect())
    }
}

/// The shape elsewhere, with a ball of this radius added.
fn shifted(shape: &Shape, by: Vec3, radius: f64) -> Shape {
    match shape.clone() {
        Shape::Point(p) if radius == 0.0 => Shape::Point(p + by),
        Shape::Point(p) => Shape::Ball { centre: p + by, radius },
        Shape::Ball { centre, radius: own } => Shape::Ball { centre: centre + by, radius: own + radius },
        Shape::Round(round) => {
            let frame = Frame { origin: round.frame.origin + by, ..round.frame };
            Shape::Round(Round { frame, tube: round.tube + radius, ..round })
        }
    }
}

impl Round {
    pub fn is_circle(&self) -> bool {
        self.radii[0] == self.radii[1]
    }

    /// The direction of x of another frame, counted in the angles of this one.
    fn turn(&self, other: &Round) -> f64 {
        other.frame.x.dot(self.frame.y).atan2(other.frame.x.dot(self.frame.x))
    }

    /// The piece that a circle in a parallel plane has, in the angles of this one.
    fn seen(&self, other: &Round) -> Option<(f64, f64)> {
        let along = self.frame.z.dot(other.frame.z).signum();
        let first = |(from, width): (f64, f64)| if along > 0.0 { from } else { from + width };
        other.range.map(|piece| (self.turn(other) + along * first(piece), piece.1))
    }

    /// Puts another piece of the same circle to this one, when both hang together. The part of a circle that a hull
    /// touches may come in many pieces, and each end of one is a place more to look at.
    pub fn join(&mut self, other: &Round) -> bool {
        const SAME: f64 = 1e-7;
        let size = self.largest();
        let near = (self.frame.origin - other.frame.origin).length() <= SAME && (size - other.largest()).abs() <= SAME;
        let level = self.frame.z.cross(other.frame.z).length() * size <= SAME;
        if !(self.is_circle() && other.is_circle() && self.tube == other.tube && near && level) {
            return false;
        }
        let (Some(one), Some(two)) = (self.range, self.seen(other)) else {
            // A whole circle has all pieces
            self.range = None;
            return true;
        };
        let more = SAME / size;
        let (gap, back) =
            ((two.0 - one.0 + more).rem_euclid(TAU) - more, (one.0 - two.0 + more).rem_euclid(TAU) - more);
        let (from, width) = if gap <= one.1 + more {
            (one.0, one.1.max(gap + two.1))
        } else if back <= two.1 + more {
            (two.0, two.1.max(back + one.1))
        } else {
            return false;
        };
        self.range = (width < TAU - more).then_some((from, width));
        true
    }

    /// Two circles around parallel axes add up to a circle, and two ellipses of one shape to one of that shape.
    fn plus(&self, other: &Round, limited: [bool; 2]) -> Option<Vec<Shape>> {
        let (a, b) = (self.frame, other.frame);
        let parallel = a.z.cross(b.z).length() < 1e-12;
        let turn = self.turn(other);
        let alike = self.is_circle() && other.is_circle()
            || turn.sin().abs() < 1e-12 && {
                let [p, q] = [self.radii[0] * other.radii[1], self.radii[1] * other.radii[0]];
                (p - q).abs() < 1e-12 * p
            };
        if !(parallel && alike) {
            return None;
        }
        let theirs = self.seen(other);
        let ranges = match (self.range.filter(|_| limited[0]), theirs.filter(|_| limited[1])) {
            (None, None) => vec![None],
            (Some(one), None) | (None, Some(one)) => vec![Some(one)],
            (Some(one), Some(two)) => shared(one, two).into_iter().map(Some).collect(),
        };
        let round = |range| Round {
            frame: Frame { origin: a.origin + b.origin, ..a },
            radii: [self.radii[0] + other.radii[0], self.radii[1] + other.radii[1]],
            range,
            tube: self.tube + other.tube,
        };
        Some(ranges.into_iter().map(|range| Shape::Round(round(range))).collect())
    }
}

/// The angles that two pieces have in common: nothing, one piece or two.
fn shared(one: (f64, f64), two: (f64, f64)) -> Vec<(f64, f64)> {
    let gap = (two.0 - one.0).rem_euclid(TAU);
    let back = (one.0 - two.0).rem_euclid(TAU);
    let mut found = Vec::new();
    if gap < one.1 {
        found.push((two.0, two.1.min(one.1 - gap)));
    }
    if back < two.1 && gap > 0.0 {
        found.push((one.0, one.1.min(two.1 - back)));
    }
    found.retain(|(_, width)| *width > END);
    found
}
