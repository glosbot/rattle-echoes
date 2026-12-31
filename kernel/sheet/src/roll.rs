// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A flat strip rolled up around the axis of a bend: places, and the exact curves that flat ones become.

use crate::flat::{Axes, down, left, up};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

/// How exactly a curve on a bend is followed by a spline, in millimetres.
const FIT: f64 = 5e-7;

/// So often a step of a fitted curve can be halved.
const HALVINGS: u32 = 30;

/// A bend in space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Roll {
    /// Where the flat pattern lies as seen from the panel before the bend.
    frame: Frame,
    axes: Axes,
    width: f64,
    /// Of the whole strip, without a sign. 0 when it lies flat.
    pub angle: f64,
    /// 1 when it bends up, -1 when it bends down.
    side: f64,
    /// Inner radius as it is bent now.
    pub radius: f64,
    thickness: f64,
    /// Its x leads from the axis to where the strip begins, its y along the strip there.
    pub axis: Frame,
}

/// Sine and cosine, exact for quarter turns.
fn turned(angle: f64) -> (f64, f64) {
    let quarters = angle / FRAC_PI_2;
    if (quarters - quarters.round()).abs() < 1e-14 {
        [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][quarters.round().rem_euclid(4.0) as usize]
    } else {
        angle.sin_cos()
    }
}

impl Roll {
    pub fn new(frame: Frame, axes: Axes, width: f64, angle: f64, radius: f64, thickness: f64, share: f64) -> Roll {
        let side = if angle < 0.0 { -1.0 } else { 1.0 };
        let whole = angle.abs();
        let angle = whole * share;
        // The strip keeps its width, so a bend that is half open has a larger radius
        let radius = if share == 1.0 { radius } else { width / angle - width / whole + radius };
        let (d, m) = (frame.vector(up(axes.along)), frame.vector(up(left(axes.along))));
        let height = if side > 0.0 { thickness + radius } else { -radius };
        let foot = up(axes.at) + Vec3::Z * if height.is_finite() { height } else { 0.0 };
        let axis = Frame { origin: frame.point(foot), x: frame.z * -side, y: m, z: d * side };
        Roll { frame, axes, width, angle, side, radius, thickness, axis }
    }

    pub fn is_flat(&self) -> bool {
        self.angle < 1e-9
    }

    /// From the axis to a height above the underside.
    pub fn radius_at(&self, height: f64) -> f64 {
        if self.side > 0.0 { self.radius + self.thickness - height } else { self.radius + height }
    }

    /// The surface at a height above the underside. `None` where a sharp fold has none.
    pub fn surface(&self, height: f64) -> Option<Surface> {
        if self.is_flat() {
            return Some(Surface::Plane { frame: Frame { origin: self.frame.point(Vec3::Z * height), ..self.frame } });
        }
        let radius = self.radius_at(height);
        (radius > 1e-9).then_some(Surface::Cylinder { frame: self.axis, radius })
    }

    /// Whether the normal of `surface` points to the underside of the sheet.
    pub fn looks_down(&self) -> bool {
        !self.is_flat() && self.side > 0.0
    }

    fn at(&self, u: f64, v: f64, height: f64) -> Vec3 {
        let (sin, cos) = turned(self.angle * (v / self.width));
        let radius = self.radius_at(height);
        // Along the axis of the bend the way counts from its own origin
        self.axis.point(Vec3::new(radius * cos, radius * sin, u * self.side))
    }

    /// Where a point of the flat strip lies.
    pub fn point(&self, flat: Vec2, height: f64) -> Vec3 {
        if self.is_flat() {
            return self.frame.point(up(flat) + Vec3::Z * height);
        }
        let local = self.axes.local(flat);
        self.at(local.x, local.y, height)
    }

    /// The flat place of a point in space, and its height above the underside. Behind the end of the strip it counts on.
    pub fn flat(&self, point: Vec3) -> (Vec2, f64) {
        if self.is_flat() {
            let p = self.frame.local(point);
            return (down(p), p.z);
        }
        let p = self.axis.local(point);
        let out = p.x.hypot(p.y);
        // Half of what is missing to a whole turn counts as before the strip
        let gap = (std::f64::consts::TAU - self.angle) / 2.0;
        let turn = (p.y.atan2(p.x) + gap).rem_euclid(std::f64::consts::TAU) - gap;
        let height = if self.side > 0.0 { self.radius + self.thickness - out } else { out - self.radius };
        (self.axes.point(p.z * self.side, turn / self.angle * self.width), height)
    }

    /// The place of the flat pattern as seen from the panel behind the bend.
    pub fn behind(&self) -> Result<Frame> {
        if self.is_flat() {
            return Ok(self.frame);
        }
        let (sin, cos) = turned(self.angle);
        let d = self.axis.z * self.side;
        let (m, n) = (self.axis.y, self.axis.x * -self.side);
        // The strip goes on straight, and its upper side leans back by the same angle
        let way = m * cos + n * (sin * self.side);
        let normal = n * cos - m * (sin * self.side);
        let end = self.at(0.0, self.width, 0.0);
        let (along, across) = (self.axes.along, left(self.axes.along));
        let x = d * along.x + way * across.x;
        let origin = end - d * self.axes.at.dot(along) - way * (self.axes.at.dot(across) + self.width);
        Frame::new(origin, normal, x).ok_or_else(|| Error::broken("a bend without a direction"))
    }

    /// The curve that a flat one becomes on the underside and on the upper side, both with the same parameters.
    pub fn curves(&self, piece: &Segment) -> Result<[Segment; 2]> {
        let heights = [0.0, self.thickness];
        let (from, to) = (self.axes.local(down(piece.start_point())), self.axes.local(down(piece.end_point())));
        if let Curve::Line { .. } = piece.curve {
            if (from.y - to.y).abs() < FIT {
                let ends = |h: f64| crate::flat::line(self.at(from.x, from.y, h), self.at(to.x, from.y, h));
                return Ok([ends(heights[0])?, ends(heights[1])?]);
            }
            if (from.x - to.x).abs() < FIT {
                let frame = Frame { origin: self.axis.point(Vec3::Z * (from.x * self.side)), ..self.axis };
                let angle = |v: f64| self.angle * (v / self.width);
                return Ok(heights.map(|h| Segment {
                    curve: Curve::Circle { frame, radius: self.radius_at(h) },
                    start: angle(from.y),
                    end: angle(to.y),
                }));
            }
        }
        self.fitted(piece)
    }

    /// Cubic splines with common knots, `FIT` near to the true curves.
    fn fitted(&self, piece: &Segment) -> Result<[Segment; 2]> {
        let span = piece.end - piece.start;
        // The place on both sides and its derivative, for t from 0 to 1 along the piece
        let true_at = |t: f64| -> [(Vec3, Vec3); 2] {
            let [p, way, _] = piece.curve.derivatives(piece.start + span * t);
            let (place, way) = (self.axes.local(down(p)), down(way) * span);
            let (along, across) = (self.axes.along.dot(way), self.axes.along.cross(way));
            [0.0, self.thickness].map(|h| {
                let radius = self.radius_at(h);
                let (sin, cos) = turned(self.angle * (place.y / self.width));
                let speed = radius * self.angle / self.width * across;
                let way = Vec3::new(-sin * speed, cos * speed, along * self.side);
                (self.at(place.x, place.y, h), self.axis.vector(way))
            })
        };
        fitted(true_at)
    }
}

/// Cubic splines with common knots, `FIT` near to `N` true curves that are given by place and derivative from 0 to 1.
pub(crate) fn fitted<const N: usize>(true_at: impl Fn(f64) -> [(Vec3, Vec3); N]) -> Result<[Segment; N]> {
    let mut steps = vec![0.0];
    let mut open = vec![(1.0, 0), (0.75, 0), (0.5, 0), (0.25, 0)];
    let mut from = 0.0;
    while let Some(&(to, depth)) = open.last() {
        let (a, b, width) = (true_at(from), true_at(to), to - from);
        let mut off: f64 = 0.0;
        for i in 1..8 {
            let s = i as f64 / 8.0;
            let (r, t) = (1.0 - s, true_at(from + width * s));
            for k in 0..N {
                let cubic = a[k].0 * (r * r * (1.0 + 2.0 * s))
                    + b[k].0 * (s * s * (3.0 - 2.0 * s))
                    + (a[k].1 * (s * r * r) - b[k].1 * (s * s * r)) * width;
                off = off.max((cubic - t[k].0).length());
            }
        }
        open.pop();
        if off <= 0.8 * FIT {
            steps.push(to);
            from = to;
        } else if depth < HALVINGS {
            open.extend([(to, depth + 1), (from + width / 2.0, depth + 1)]);
        } else {
            return Err(Error::refused(format!("a border on a bend could not be followed to {FIT} mm")));
        }
    }
    let mut knots = vec![0.0; 4];
    for (i, to) in steps.iter().enumerate().skip(1) {
        knots.extend(std::iter::repeat_n(*to, if i + 1 == steps.len() { 4 } else { 2 }));
    }
    Ok(std::array::from_fn(|k| {
        let mut points = Vec::new();
        for (i, ends) in steps.windows(2).enumerate() {
            let (a, b, third) = (true_at(ends[0])[k], true_at(ends[1])[k], (ends[1] - ends[0]) / 3.0);
            if i == 0 {
                points.push(a.0);
            }
            points.extend([a.0 + a.1 * third, b.0 - b.1 * third]);
            if i + 2 == steps.len() {
                points.push(b.0);
            }
        }
        let spline = Spline { degree: 3, knots: knots.clone(), points, weights: Vec::new() };
        Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
    }))
}
