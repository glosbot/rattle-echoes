// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! When two surfaces are the same one.
//!
//! Only the points count that a surface consists of. So the same surface may come in another frame, with its normal on
//! the other side, with its origin elsewhere on the plane or the axis, a cone from the other side of its tip, and a
//! spline surface with u and v turned round or exchanged.
//!
//! - Two surfaces are the same when neither leaves the other by more than `SAME`, 1e-6 mm.
//! - Planes, cylinders and cones have no end. They are compared as far as `REACH`, 1 m, around both origins. So two
//!   planes may differ by 1e-9 in direction when they agree at their origins, and by less when they do not.
//! - Surfaces of different kinds are different, but a flat spline surface counts as a plane (`Surface::plain`).
//! - Spline surfaces are the same when they have the same degrees and knots and their points agree. One surface written
//!   with different knots counts as two, and so do two pieces of one surface: a spline surface has borders.

use crate::{Frame, SplineSurface, Surface};
use num::{Vec2, Vec3};

/// How far, in millimetres, two surfaces that count as one may lie apart.
const SAME: f64 = 1e-6;
/// How far around their origins endless surfaces are compared.
const REACH: f64 = 1000.0;
/// Knots and weights that differ by less than this share of themselves differ by rounding.
const ROUNDING: f64 = 1e-12;

impl Surface {
    /// How far apart two surfaces lie at most, when they are the same one. `None` when they are not.
    pub fn same(&self, other: &Surface) -> Option<f64> {
        if self.check().is_err() || other.check().is_err() {
            return None;
        }
        let gap = match (self, other) {
            (Surface::Plane { frame: a }, Surface::Plane { frame: b }) => {
                let way = b.origin - a.origin;
                let apart = way.dot(a.z).abs().max(way.dot(b.z).abs());
                if apart > SAME {
                    return None;
                }
                apart + tilted(a, b)
            }
            (Surface::Cylinder { frame: a, radius: r }, Surface::Cylinder { frame: b, radius: s }) => {
                let wider = (r - s).abs();
                if wider > SAME {
                    return None;
                }
                wider + beside(a, b) + tilted(a, b)
            }
            (
                Surface::Cone { frame: a, radius: r, half_angle: f },
                Surface::Cone { frame: b, radius: s, half_angle: g },
            ) => {
                // The outline in the plane of the axis: how far from it, and how high. Seen from a, b may stand on its
                // head, and its line may be the one across the axis. Each line is taken where it passes closest to its
                // own origin, because the radius beside the origin of a flat cone can be far away.
                let turned = if a.z.dot(b.z) < 0.0 { -1.0 } else { 1.0 };
                let height = Vec2::new(0.0, (b.origin - a.origin).dot(a.z));
                let way = Vec2::new(f.sin(), f.cos());
                let from = Vec2::new(f.cos(), -f.sin()) * (r * f.cos());
                let line = |side: f64| {
                    let along = Vec2::new(side * g.sin(), turned * g.cos());
                    let to = height + Vec2::new(side * g.cos(), -turned * g.sin()) * (s * g.cos());
                    let step = to - from;
                    way.cross(step).abs().max(along.cross(step).abs()) + REACH * way.cross(along).abs()
                };
                // Moved sideways, a cone moves only by this share across its surface.
                line(1.0).min(line(-1.0)) + beside(a, b) * f.cos().max(g.cos()) + tilted(a, b)
            }
            (Surface::Sphere { frame: a, radius: r }, Surface::Sphere { frame: b, radius: s }) => {
                (r - s).abs() + (b.origin - a.origin).length()
            }
            (Surface::Torus { frame: a, major: r, minor: p }, Surface::Torus { frame: b, major: s, minor: q }) => {
                let tilt = (r + p) * a.z.cross(b.z).length();
                (r - s).abs() + (p - q).abs() + (b.origin - a.origin).length() + tilt
            }
            (Surface::Spline(a), Surface::Spline(b)) => a.same(b)?,
            _ => return None,
        };
        (gap <= SAME).then_some(gap)
    }

    /// A flat spline surface as a plane, with the normal on the same side. Everything else stays as it is.
    pub fn plain(self) -> Surface {
        match &self {
            Surface::Spline(spline) => spline.flat().map_or(self, |frame| Surface::Plane { frame }),
            _ => self,
        }
    }
}

/// How far beside the axis of one frame the origin of the other lies.
fn beside(a: &Frame, b: &Frame) -> f64 {
    let way = b.origin - a.origin;
    way.cross(a.z).length().max(way.cross(b.z).length())
}

/// How far two axes through one point come apart within `REACH`.
fn tilted(a: &Frame, b: &Frame) -> f64 {
    REACH * a.z.cross(b.z).length()
}

impl SplineSurface {
    /// `Surface::same` for two spline surfaces.
    fn same(&self, other: &SplineSurface) -> Option<f64> {
        if self.points.len() != other.points.len() || self.weights.len() != other.weights.len() {
            return None;
        }
        let (count_u, count_v, step) = (self.count_u(), self.count_v(), other.count_v());
        let mut least: Option<f64> = None;
        for way in 0..8 {
            let [swapped, back_u, back_v] = [4, 2, 1].map(|bit| way & bit != 0);
            // The number of the point of `other` that lies where the point (i, j) does.
            let place = |i: usize, j: usize| {
                let i = if back_u { count_u - 1 - i } else { i };
                let j = if back_v { count_v - 1 - j } else { j };
                if swapped { j * step + i } else { i * step + j }
            };
            let (across, along) = if swapped { (other.v(), other.u()) } else { (other.u(), other.v()) };
            if across.0 != self.degree_u || along.0 != self.degree_v || across.1.len() != self.knots_u.len() {
                continue;
            }
            let apart = |i: usize, j: usize| (self.points[i * count_v + j] - other.points[place(i, j)]).length();
            // Two corners are enough to see that most ways do not fit.
            let ends = apart(0, 0).max(apart(count_u - 1, count_v - 1));
            if ends > SAME || !same_knots(self.u(), across, back_u) || !same_knots(self.v(), along, back_v) {
                continue;
            }
            let all = || (0..count_u).flat_map(|i| (0..count_v).map(move |j| (i, j)));
            let gap = all().map(|(i, j)| apart(i, j)).fold(0.0, f64::max);
            // Weights that are all twice as large mean the same.
            let weight =
                |k: usize, l: usize| self.weights[k] * other.weights[place(0, 0)] - other.weights[l] * self.weights[0];
            let even = self.weights.is_empty()
                || all().all(|(i, j)| {
                    let k = i * count_v + j;
                    weight(k, place(i, j)).abs() <= ROUNDING * self.weights[k] * other.weights[place(0, 0)]
                });
            if even && least.is_none_or(|least| gap < least) {
                least = Some(gap);
            }
        }
        least
    }

    fn u(&self) -> (usize, &[f64]) {
        (self.degree_u, &self.knots_u)
    }

    fn v(&self) -> (usize, &[f64]) {
        (self.degree_v, &self.knots_v)
    }

    /// The plane that holds the whole surface, with z on the side of its normal.
    fn flat(&self) -> Option<Frame> {
        let farthest = |away: &dyn Fn(Vec3) -> f64| {
            let first = self.points[0];
            self.points.iter().fold(first, |best, &p| if away(p) > away(best) { p } else { best })
        };
        let origin = self.points[0];
        let x = (farthest(&|p| (p - origin).length()) - origin).unit()?;
        let beside = farthest(&|p| (p - origin).cross(x).length()) - origin;
        if beside.cross(x).length() <= SAME {
            return None;
        }
        let frame = Frame::new(origin, x.cross(beside), x)?;
        if self.points.iter().any(|&p| (p - origin).dot(frame.z).abs() > SAME) {
            return None;
        }
        let ((from_u, to_u), (from_v, to_v)) = (self.domain_u(), self.domain_v());
        let normal = self.normal((from_u + to_u) / 2.0, (from_v + to_v) / 2.0)?;
        Some(if normal.dot(frame.z) < 0.0 { Frame { y: -frame.y, z: -frame.z, ..frame } } else { frame })
    }
}

/// Do the knots divide their range alike, one of them walked backwards when `back` is set?
fn same_knots((degree, a): (usize, &[f64]), (_, b): (usize, &[f64]), back: bool) -> bool {
    let share = |knots: &[f64], i: usize| {
        let (first, last) = (knots[degree], knots[knots.len() - 1 - degree]);
        (knots[i] - first) / (last - first)
    };
    (0..a.len()).all(|i| {
        let other = if back { 1.0 - share(b, b.len() - 1 - i) } else { share(b, i) };
        (share(a, i) - other).abs() <= ROUNDING
    })
}
