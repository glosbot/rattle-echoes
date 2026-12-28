// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parabola, hyperbola and the conic between two ends by its fullness. `Curve` has no kind of its own for them: a piece
//! of each is exactly a spline of degree 2, and `piece` gives it.

use crate::curve_tools::integral;
use crate::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3, root};
use std::sync::Arc;

/// A fullness this near to one half is a parabola.
const LEVEL: f64 = 1e-12;

/// All places as far from the focus as from the directrix. The tip is the origin of the frame, and it opens along x. The
/// point at t is x t² / (4 focal) + y t.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parabola {
    /// The tip, the way in which it opens, and its plane.
    pub frame: Frame,
    /// From the tip to the focus, in millimetres, above 0.
    pub focal: f64,
}

/// One branch of a hyperbola. The point at t is x major cosh t + y minor sinh t.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hyperbola {
    /// The centre; the branch opens along x.
    pub frame: Frame,
    /// From the centre to the tip, in millimetres, above 0.
    pub major: f64,
    /// How steep it is: the asymptotes rise by minor / major. Above 0.
    pub minor: f64,
}

/// The arc of a conic that leaves `start` towards `apex` and reaches `end` coming from `apex`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conic {
    /// The first point.
    pub start: Vec3,
    /// Where the tangents at both ends meet.
    pub apex: Vec3,
    /// The last point.
    pub end: Vec3,
    /// The fullness, between 0 and 1: the share of the way from the middle of the ends to the apex that the arc reaches.
    /// Below 0.5 it is an ellipse, at 0.5 a parabola, above a hyperbola.
    pub rho: f64,
}

/// The whole curve of which a conic is an arc, with the parameters of both ends.
#[derive(Clone, Debug, PartialEq)]
pub enum Whole {
    /// An ellipse, or a circle.
    Ellipse(Segment),
    /// A parabola from one parameter to another.
    Parabola(Parabola, [f64; 2]),
    /// A hyperbola from one parameter to another.
    Hyperbola(Hyperbola, [f64; 2]),
}

fn is_size(value: f64) -> bool {
    value > 0.0 && value.is_finite()
}

fn no_size(name: &str) -> Error {
    Error::refused(format!("the {name} is not above 0"))
}

fn range(from: f64, to: f64) -> Result<(f64, f64)> {
    if !(from.is_finite() && to.is_finite() && from != to) {
        return Err(Error::refused("a piece of a conic needs two different ends"));
    }
    Ok((from.min(to), from.max(to)))
}

impl Parabola {
    /// Refused is a focal length that is not above 0.
    pub fn new(frame: Frame, focal: f64) -> Result<Parabola> {
        if is_size(focal) { Ok(Parabola { frame, focal }) } else { Err(no_size("focal length")) }
    }

    /// By the directrix, any point of it with its direction, and the focus.
    pub fn from_focus(directrix: Vec3, along: Vec3, focus: Vec3) -> Result<Parabola> {
        let along = along.unit().ok_or_else(|| Error::refused("the directrix has no direction"))?;
        let away = focus - directrix;
        let across = away - along * away.dot(along);
        let distance = across.length();
        let x = across
            .unit()
            .filter(|_| distance > 1e-9)
            .ok_or_else(|| Error::refused("the focus lies on the directrix"))?;
        let origin = focus - x * (distance / 2.0);
        Ok(Parabola { frame: Frame { origin, x, y: along, z: x.cross(along) }, focal: distance / 2.0 })
    }

    /// The point at t.
    pub fn point(&self, t: f64) -> Vec3 {
        self.derivatives(t)[0]
    }

    /// The point with the first and the second derivative there.
    pub fn derivatives(&self, t: f64) -> [Vec3; 3] {
        let Frame { origin, x, y, .. } = self.frame;
        let half = 0.5 / self.focal;
        [origin + x * (t * t * half * 0.5) + y * t, x * (t * half) + y, x * half]
    }

    /// The focus.
    pub fn focus(&self) -> Vec3 {
        self.frame.origin + self.frame.x * self.focal
    }

    /// The directrix. Its parameter is that of the parabola: the point at t lies across from it.
    pub fn directrix(&self) -> Curve {
        Curve::Line { origin: self.frame.origin - self.frame.x * self.focal, direction: self.frame.y }
    }

    /// The parameter of the nearest point. Of two that are equally near it is the one on the side of y.
    pub fn nearest(&self, p: Vec3) -> f64 {
        let local = self.frame.local(p);
        // The way to p is square to the curve where t³ + 2 bt - 2 c = 0; the root on p's side is the nearest
        let square = 4.0 * self.focal * self.focal;
        let (b, c) = (square * (1.0 - local.x / (2.0 * self.focal)), square * local.y.abs());
        let t = if c == 0.0 {
            (-2.0 * b).max(0.0).sqrt()
        } else {
            let most = 2.0 * (2.0 * b.abs()).sqrt().max((2.0 * c).cbrt());
            root(|t| ((t * t + 2.0 * b) * t - 2.0 * c, 3.0 * t * t + 2.0 * b), 0.0, most).unwrap_or(0.0)
        };
        if local.y < 0.0 { -t } else { t }
    }

    /// The length between two parameters, never below 0.
    pub fn length(&self, from: f64, to: f64) -> f64 {
        let part = |t: f64| {
            let u = t.abs() / (2.0 * self.focal);
            let long = self.focal * (u * u.hypot(1.0) + (u + u.hypot(1.0)).ln());
            if t < 0.0 { -long } else { long }
        };
        // Near the tip the logarithm would lose digits
        if from.abs().max(to.abs()) < 0.02 * self.focal {
            return integral(&|t| self.derivatives(t)[1].length(), from.min(to), from.max(to));
        }
        (part(to) - part(from)).abs()
    }

    /// The piece between two parameters, walked from the first to the second: exactly a spline of degree 2 with the same
    /// parameter.
    pub fn piece(&self, from: f64, to: f64) -> Result<Segment> {
        let (low, high) = range(from, to)?;
        let Frame { origin, x, y, .. } = self.frame;
        let corner = origin + x * (low / (4.0 * self.focal) * high) + y * ((low + high) * 0.5);
        let points = vec![self.point(low), corner, self.point(high)];
        let spline = Spline { degree: 2, knots: vec![low, low, low, high, high, high], points, weights: Vec::new() };
        spline.check().map_err(Error::refused)?;
        Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: from, end: to })
    }
}

impl Hyperbola {
    /// Refused are sizes that are not above 0.
    pub fn new(frame: Frame, major: f64, minor: f64) -> Result<Hyperbola> {
        if !is_size(major) {
            return Err(no_size("major radius"));
        }
        if is_size(minor) { Ok(Hyperbola { frame, major, minor }) } else { Err(no_size("minor radius")) }
    }

    /// By the tip of the branch, another point of it, and the centre.
    pub fn from_centre(centre: Vec3, tip: Vec3, through: Vec3) -> Result<Hyperbola> {
        let away = tip - centre;
        let x = away.unit().ok_or_else(|| Error::refused("the tip lies in the centre"))?;
        let (major, reach) = (away.length(), through - centre);
        let along = reach.dot(x);
        let across = reach - x * along;
        let y = across
            .unit()
            .filter(|_| across.length() > 1e-9)
            .ok_or_else(|| Error::refused("the three points lie on one line"))?;
        if along <= major {
            return Err(Error::refused("no branch with this tip goes through the point"));
        }
        let ratio = along / major;
        let minor = across.length() / ((ratio - 1.0) * (ratio + 1.0)).sqrt();
        Hyperbola::new(Frame { origin: centre, x, y, z: x.cross(y) }, major, minor)
    }

    /// The point at t.
    pub fn point(&self, t: f64) -> Vec3 {
        self.derivatives(t)[0]
    }

    /// The point with the first and the second derivative there.
    pub fn derivatives(&self, t: f64) -> [Vec3; 3] {
        let (cosh, sinh) = (t.cosh(), t.sinh());
        let Frame { origin, x, y, .. } = self.frame;
        let away = x * (self.major * cosh) + y * (self.minor * sinh);
        [origin + away, x * (self.major * sinh) + y * (self.minor * cosh), away]
    }

    /// From the centre to a focus.
    pub fn focal(&self) -> f64 {
        self.major.hypot(self.minor)
    }

    /// The focus inside of this branch, then the one of the other branch.
    pub fn foci(&self) -> [Vec3; 2] {
        let way = self.frame.x * self.focal();
        [self.frame.origin + way, self.frame.origin - way]
    }

    /// The distance to a focus divided by that to its directrix: above 1.
    pub fn eccentricity(&self) -> f64 {
        self.focal() / self.major
    }

    /// The directrix on the side of this branch, then that of the other one.
    pub fn directrices(&self) -> [Curve; 2] {
        let way = self.frame.x * (self.major / self.eccentricity());
        [way, -way].map(|way| Curve::Line { origin: self.frame.origin + way, direction: self.frame.y })
    }

    /// The lines that the ends of the branch come near to: for growing t, then for falling t. Both start in the centre.
    pub fn asymptotes(&self) -> [Curve; 2] {
        let long = self.focal();
        [self.minor, -self.minor].map(|minor| Curve::Line {
            origin: self.frame.origin,
            direction: self.frame.x * (self.major / long) + self.frame.y * (minor / long),
        })
    }

    /// The other branch, opening the other way.
    pub fn other_branch(&self) -> Hyperbola {
        let Frame { origin, x, y, z } = self.frame;
        Hyperbola { frame: Frame { origin, x: -x, y: -y, z }, ..*self }
    }

    /// The branch between the same asymptotes that opens along y.
    pub fn conjugate(&self) -> Hyperbola {
        let Frame { origin, x, y, z } = self.frame;
        Hyperbola { frame: Frame { origin, x: y, y: -x, z }, major: self.minor, minor: self.major }
    }

    /// The parameter of the nearest point. Of two that are equally near it is the one on the side of y.
    pub fn nearest(&self, p: Vec3) -> f64 {
        let local = self.frame.local(p);
        let (a, b) = (self.major * local.x, self.minor * local.y.abs());
        let square = self.focal() * self.focal();
        // The way to p is square to the curve where square sinh t = a tanh t + b; there is one such t on p's side
        let t = if b == 0.0 {
            let cosh = (a / square).max(1.0);
            (cosh + ((cosh - 1.0) * (cosh + 1.0)).sqrt()).ln()
        } else {
            let sinh = (a.abs() + b) / square;
            let most = 2.0 * (sinh + sinh.hypot(1.0)).ln() + 1e-300;
            let function = |t: f64| {
                let (tanh, cosh) = (t.tanh(), t.cosh());
                (square * t.sinh() - a * tanh - b, square * cosh - a / (cosh * cosh))
            };
            root(function, 0.0, most).unwrap_or(0.0)
        };
        if local.y < 0.0 { -t } else { t }
    }

    /// The length between two parameters, never below 0.
    pub fn length(&self, from: f64, to: f64) -> f64 {
        integral(&|t| self.derivatives(t)[1].length(), from.min(to), from.max(to))
    }

    /// The piece between two parameters, walked from the first to the second: exactly a spline of degree 2 with weights.
    /// Its parameter is t at both ends and at the knots, and nearly t between them.
    pub fn piece(&self, from: f64, to: f64) -> Result<Segment> {
        let (low, high) = range(from, to)?;
        if low.abs().max(high.abs()) > 300.0 {
            return Err(Error::refused("the piece of the hyperbola has no finite end"));
        }
        let count = ((high - low) / 2.0).ceil().max(1.0) as usize;
        let half = (high - low) / (2 * count) as f64;
        let (mut knots, mut points, mut weights) = (vec![low; 3], Vec::new(), Vec::new());
        for i in 0..=2 * count {
            let t = if i == 2 * count { high } else { low + half * i as f64 };
            let point = self.point(t);
            if i % 2 == 0 {
                points.push(point);
                weights.push(1.0);
                knots.extend(vec![t; if i == 0 { 0 } else { 2 }]);
            } else {
                points.push(self.frame.origin + (point - self.frame.origin) / half.cosh());
                weights.push(half.cosh());
            }
        }
        knots.push(high);
        let spline = Spline { degree: 2, knots, points, weights };
        spline.check().map_err(Error::refused)?;
        Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start: from, end: to })
    }
}

impl Conic {
    /// Refused are a fullness that is not between 0 and 1, and three points on one line.
    pub fn new(start: Vec3, apex: Vec3, end: Vec3, rho: f64) -> Result<Conic> {
        if !(rho > 0.0 && rho < 1.0) {
            return Err(Error::refused("the fullness of a conic lies between 0 and 1"));
        }
        let (one, two) = (apex - start, end - start);
        let wide = one.length().max(two.length());
        let height = one.cross(two).length();
        if !(height > 1e-9 * wide.max(1.0) && height.is_finite()) {
            return Err(Error::refused("the ends and the apex of a conic lie on one line"));
        }
        Ok(Conic { start, apex, end, rho })
    }

    /// The arc that also goes through a point inside the triangle of the ends and the apex.
    pub fn through(start: Vec3, apex: Vec3, end: Vec3, point: Vec3) -> Result<Conic> {
        let flat = Conic::new(start, apex, end, 0.5)?;
        let normal = (apex - start).cross(end - start);
        let square = normal.dot(normal);
        if (point - start).dot(normal).abs() > 1e-6 * square.sqrt() {
            return Err(Error::refused("the point lies beside the plane of the conic"));
        }
        // The shares of the three corners in the point
        let first = (apex - point).cross(end - point).dot(normal) / square;
        let last = (apex - start).cross(point - start).dot(normal) / square;
        let middle = 1.0 - first - last;
        if !(first > 1e-12 && last > 1e-12 && middle > 1e-12) {
            return Err(Error::refused("the point does not lie inside the triangle of the ends and the apex"));
        }
        let weight = middle / (2.0 * (first * last).sqrt());
        Conic::new(flat.start, flat.apex, flat.end, weight / (1.0 + weight))
    }

    fn weight(&self) -> f64 {
        self.rho / (1.0 - self.rho)
    }

    fn middle(&self) -> Vec3 {
        (self.start + self.end) * 0.5
    }

    /// The point of the arc that lies between the apex and the middle of the ends, where it runs along their line.
    pub fn shoulder(&self) -> Vec3 {
        self.middle() * (1.0 - self.rho) + self.apex * self.rho
    }

    /// The arc as an exact spline of degree 2, with parameters from 0 to 1.
    pub fn segment(&self) -> Segment {
        let weights = if self.is_parabola() { Vec::new() } else { vec![1.0, self.weight(), 1.0] };
        let spline = Spline {
            degree: 2,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            points: vec![self.start, self.apex, self.end],
            weights,
        };
        Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
    }

    fn is_parabola(&self) -> bool {
        (self.rho - 0.5).abs() <= LEVEL
    }

    /// The whole curve to which the arc belongs. An error only where a fullness next to 0.5 makes it larger than numbers.
    pub fn whole(&self) -> Result<Whole> {
        let lost = || Error::refused("the whole curve of this conic is too large");
        let (middle, half) = (self.middle(), (self.end - self.start) * 0.5);
        let normal = (self.apex - self.start).cross(self.end - self.start).unit().ok_or_else(lost)?;
        // From the tangents to the end of the larger axis, seen against the normal
        let frame = |origin: Vec3, x: Vec3, y: Vec3| {
            let x = x.unit()?;
            let z = if x.cross(y).dot(normal) < 0.0 { -normal } else { normal };
            Some(Frame { origin, x, y: z.cross(x), z })
        };
        if self.is_parabola() {
            // The point at s from -1 to 1 is shoulder + half s + sink s²
            let sink = (middle - self.apex) * 0.5;
            let tip = -half.dot(sink) / (2.0 * sink.dot(sink));
            let along = half + sink * (2.0 * tip);
            let origin = self.shoulder() + half * tip + sink * (tip * tip);
            let frame = frame(origin, sink, along).ok_or_else(lost)?;
            let focal = along.dot(along) / (4.0 * sink.length());
            let ends = [-1.0, 1.0].map(|s| along.length() * (s - tip));
            return Ok(Whole::Parabola(Parabola::new(frame, focal)?, ends));
        }
        let weight = self.weight();
        let rest = (1.0 - weight) * (1.0 + weight);
        let centre = (middle - self.apex * (weight * weight)) / rest;
        // Two half diameters, each along the tangent at the end of the other one
        let (one, two) = (self.shoulder() - centre, half / rest.abs().sqrt());
        let (mix, own) = (2.0 * one.dot(two), (one.dot(one), two.dot(two)));
        if weight < 1.0 {
            let turn = 0.5 * mix.atan2(own.0 - own.1);
            let (sin, cos) = turn.sin_cos();
            let (x, y) = (one * cos + two * sin, two * cos - one * sin);
            let reach = rest.sqrt().atan2(weight);
            let frame = frame(centre, x, y).ok_or_else(lost)?;
            let (major, minor) = (x.length(), y.length());
            let curve = if major - minor <= 1e-12 * major {
                Curve::Circle { frame, radius: major }
            } else {
                Curve::Ellipse { frame, major, minor }
            };
            return Ok(Whole::Ellipse(Segment { curve, start: -reach - turn, end: reach - turn }));
        }
        let turn = 0.5 * (-mix / (own.0 + own.1)).atanh();
        let (cosh, sinh) = (turn.cosh(), turn.sinh());
        let (x, y) = (one * cosh + two * sinh, one * sinh + two * cosh);
        let reach = (weight + (-rest).sqrt()).ln();
        let frame = frame(centre, x, y).ok_or_else(lost)?;
        let hyperbola = Hyperbola::new(frame, x.length(), y.length())?;
        Ok(Whole::Hyperbola(hyperbola, [-reach - turn, reach - turn]))
    }
}
